// Timeline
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

//! # Timeline
//!
//! A [`Timeline`] is a Gantt chart: rows of work over time, for project and planning
//! applications.  Each row is a task, a bar from its start to its end that fills as it
//! progresses, or a milestone, a diamond at one moment.  Arrows run from each task to the tasks
//! that wait for it.
//!
//! ```text
//!   Task           |        November 2026              |
//!                  | 2  | 9  | 16 | 23 | 30 |           |
//!   Research       |[####==]                           |
//!   Design         |     └─>[###=====]                 |
//!   Review         |                 └─> ◆  11/20/2026 |
//! ```
//!
//! The list of names at the left and the chart scroll up and down together.  The time axis has
//! two bands, the larger unit above the smaller, and zooms from [hours](TimelineZoom::Hours) to
//! [years](TimelineZoom::Years).  A line marks the time now.
//!
//! # The items
//!
//! The timeline holds its rows, as [`TimelineItem`]s: give them with [`Timeline::items`] or
//! [`Timeline::set_items`], and read them back with [`Timeline::get_items`].  An item names the
//! items it waits for with [`TimelineItem::after`]; the arrow runs from the end of each of those
//! to its start.
//!
//! Times are wall-clock times, a [`Date`] and a [`Time`] of day, to the minute: Pushrod's
//! locale has no time zones.  The month and weekday names, the way dates are written, and the
//! first day of the week follow the [`locale`].
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click a row, its name, or its bar | selects it |
//! | Drag a bar or a milestone (when [editable](Timeline::editable)) | moves it in time |
//! | Drag the left or right edge of a bar (when editable) | changes when it starts or ends |
//! | Wheel, Up, Down | scrolls the rows; Up and Down select the row above or below |
//! | Shift+wheel, sideways wheel, Left, Right | scrolls the time |
//! | Ctrl+wheel, `+`, `-` | zooms in or out, keeping the time under the pointer in place |
//! | Home | shows the time now |
//! | Escape | abandons a drag |
//!
//! A drag moves by whole steps of the zoom: 15 minutes at [`Hours`](TimelineZoom::Hours), a day
//! otherwise.  A bar is never shorter than one step, unless it already was.
//!
//! The scroll bars are parts: `"rows"` and `"time"`.
//!
//! # Events
//!
//! When the user moved or resized an item, the timeline posts [`TimelineChanged`] with the item
//! as it now is; register for it with [`TimelineCallbacks`].  Selecting a row emits the core's
//! `SelectionChanged { id }`.  Changing the timeline from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::calendar::Date;
//! use pushrod_extra_widgets::time_field::Time;
//! use pushrod_extra_widgets::timeline::{
//!     Timeline, TimelineCallbacks, TimelineItem, TimelineZoom,
//! };
//!
//! let day = |day| (Date::new(2026, 11, day).unwrap(), Time::default());
//! let mut engine: Engine<u32> = Engine::new(size(640, 340), 30);
//! let timeline = engine.add_widget(
//!     Timeline::new()
//!         .items([
//!             TimelineItem::task(1, "Research", day(2), day(6)).progress(1.0),
//!             TimelineItem::task(2, "Design", day(9), day(17)).progress(0.4).after(1),
//!             TimelineItem::milestone(3, "Review", day(20)).after(2),
//!         ])
//!         .zoom(TimelineZoom::Days)
//!         .editable(true)
//!         .at(10, 10),
//! );
//!
//! engine.on_timeline_change(timeline, |changes, _ui, _id, _change, _item| *changes += 1);
//!
//! let timeline = engine.widgets().get_as::<Timeline>(timeline).unwrap();
//!
//! assert_eq!(timeline.get_items().len(), 3);
//! ```

mod axis;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::locale;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

use crate::calendar::Date;
use crate::time_field::Time;
use axis::{DAY, Unit, minute_of, moment_of, next_start, starts};

/// The width of a new timeline, as in the mockup.
const WIDTH: u32 = 600;

/// The height of a new timeline, as in the mockup.
const HEIGHT: u32 = 300;

/// The width of the list of names, unless set.
const LIST: i32 = 150;

/// The narrowest and widest the list of names may be set.
const LIST_RANGE: (i32, i32) = (40, 400);

/// The height of each band of the time axis; the axis is two bands, and the line under it is
/// the next row of pixels.
const BAND: i32 = 18;

/// The height of the time axis.
const HEAD: i32 = 2 * BAND;

/// The height of a row.
const ROW: i32 = 26;

/// The height of a task's bar.
const BAR: i32 = 14;

/// Half the width and height of a milestone's diamond.
const DIAMOND: i32 = 6;

/// How far an arrow leaves a bar's end, and comes into a bar's start, before it turns.
const ELBOW: i32 = 6;

/// How near a bar's end, in pixels, a press resizes it instead of moving it.
const GRIP: i32 = 4;

/// How far the pointer moves, in pixels, before a press becomes a drag.
const SLACK: i32 = 3;

/// The space the time axis leaves before the first item and after the last, in pixels.
const MARGIN: f64 = 40.0;

/// The font size of the names; the axis's upper band is 2 smaller, and its lower band and the
/// notes beside the bars 3.
const FONT_SIZE: u16 = 13;

/// The color of the grid's lines.
const RULE: Color = Color::RGBA(200, 200, 200, 255);

/// The color of the axis's labels and the notes beside the bars.
const SOFT: Color = Color::RGBA(90, 90, 90, 255);

/// The fill of a bar, and of a milestone being dragged.
const PAPER: Color = Color::RGBA(236, 236, 236, 255);

/// The timeline's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 3] = ["zoom", "editable", "list_width"];

/// The events a timeline emits, for the registry.
pub(crate) const TIMELINE_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "TimelineChanged",
        "The user moved an item, or changed when a task starts or ends, by dragging.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("change", "TimelineChange"),
            PayloadField::new("item", "TimelineItem"),
        ],
    )
    .default_event()
    .with_callback("on_timeline_change"),
    EventInfo::new(
        "SelectionChanged",
        "The user selected another row, or none.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_selection_change"),
];

/// One row of a [`Timeline`]: a task, which takes time and has progress, or a milestone, a
/// single moment.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::calendar::Date;
/// use pushrod_extra_widgets::time_field::Time;
/// use pushrod_extra_widgets::timeline::TimelineItem;
///
/// let day = |day| (Date::new(2026, 11, day).unwrap(), Time::default());
/// let design = TimelineItem::task(2, "Design", day(9), day(17)).progress(0.4).after(1);
/// let review = TimelineItem::milestone(3, "Review", day(20)).after(2);
///
/// assert_eq!(design.get_progress(), 0.4);
/// assert_eq!(design.dependencies(), &[1]);
/// assert!(review.is_milestone());
/// assert_eq!(review.start(), review.end());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineItem {
    /// The number the application knows the item by.
    id: u64,
    /// The name in the list.
    name: String,
    /// When it starts, in minutes since 1970.
    start: i64,
    /// When it ends, in minutes since 1970; the same as `start` for a milestone.
    end: i64,
    /// How much is done, from 0 to 1.
    progress: f32,
    /// Whether it is a milestone.
    milestone: bool,
    /// The items it waits for.
    after: Vec<u64>,
}

impl TimelineItem {
    /// Creates a task: a bar from one moment to another, with nothing done yet.
    ///
    /// # Arguments
    ///
    /// * `id` - The number the application knows it by, which arrows and events name.
    /// * `name` - The name in the list.
    /// * `start` - The day and time it starts.
    /// * `end` - The day and time it ends; a task that would end before it starts ends when it
    ///   starts.  A task of whole days ends at midnight after its last day.
    ///
    /// # Returns
    ///
    /// The task.
    pub fn task(id: u64, name: impl Into<String>, start: (Date, Time), end: (Date, Time)) -> Self {
        let start = minute_of(start.0, start.1);

        Self {
            id,
            name: name.into(),
            start,
            end: minute_of(end.0, end.1).max(start),
            progress: 0.0,
            milestone: false,
            after: Vec::new(),
        }
    }

    /// Creates a milestone: a diamond at one moment, such as a review or a release.
    ///
    /// # Arguments
    ///
    /// * `id` - The number the application knows it by, which arrows and events name.
    /// * `name` - The name in the list.
    /// * `at` - The day and time it is.
    ///
    /// # Returns
    ///
    /// The milestone.
    pub fn milestone(id: u64, name: impl Into<String>, at: (Date, Time)) -> Self {
        let at = minute_of(at.0, at.1);

        Self {
            id,
            name: name.into(),
            start: at,
            end: at,
            progress: 0.0,
            milestone: true,
            after: Vec::new(),
        }
    }

    /// Sets how much of a task is done; the bar fills from its start that far.  A milestone
    /// keeps it but doesn't show it.
    ///
    /// # Arguments
    ///
    /// * `done` - From 0 (nothing) to 1 (all of it); kept in that range.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn progress(mut self, done: f32) -> Self {
        self.progress = if done.is_nan() {
            0.0
        } else {
            done.clamp(0.0, 1.0)
        };
        self
    }

    /// Makes the item wait for another: an arrow runs from the other's end to this one's start.
    /// Call it once for each item waited for.
    ///
    /// # Arguments
    ///
    /// * `id` - The other item's number.  One that isn't in the timeline draws no arrow.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn after(mut self, id: u64) -> Self {
        if id != self.id && !self.after.contains(&id) {
            self.after.push(id);
        }

        self
    }

    /// Returns the number the application knows the item by.
    ///
    /// # Returns
    ///
    /// The number.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the name in the list.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns when the item starts.
    ///
    /// # Returns
    ///
    /// The day and the time of day.
    pub fn start(&self) -> (Date, Time) {
        moment_of(self.start)
    }

    /// Returns when the item ends.
    ///
    /// # Returns
    ///
    /// The day and the time of day; the same as [`start`](Self::start) for a milestone.
    pub fn end(&self) -> (Date, Time) {
        moment_of(self.end)
    }

    /// Returns how much of the task is done.
    ///
    /// # Returns
    ///
    /// From 0 to 1.
    pub fn get_progress(&self) -> f32 {
        self.progress
    }

    /// Returns whether the item is a milestone.
    ///
    /// # Returns
    ///
    /// `true` for a milestone, `false` for a task.
    pub fn is_milestone(&self) -> bool {
        self.milestone
    }

    /// Returns the items this one waits for.
    ///
    /// # Returns
    ///
    /// Their numbers, in the order given to [`after`](Self::after).
    pub fn dependencies(&self) -> &[u64] {
        &self.after
    }
}

/// How much time a [`Timeline`] fits across its width, and the units of its axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum TimelineZoom {
    /// 48 pixels an hour; the axis shows days over hours.
    Hours,
    /// 28 pixels a day; the axis shows months over days.
    #[default]
    Days,
    /// 10 pixels a day; the axis shows months over weeks.
    Weeks,
    /// 3 pixels a day; the axis shows years over months.
    Months,
    /// 120 pixels a year; the axis shows decades over years.
    Years,
}

impl TimelineZoom {
    /// Every zoom, from the nearest to the farthest.
    const ALL: [Self; 5] = [
        Self::Hours,
        Self::Days,
        Self::Weeks,
        Self::Months,
        Self::Years,
    ];

    /// Returns the zoom's name, as forms write it.
    fn name(self) -> &'static str {
        match self {
            Self::Hours => "hours",
            Self::Days => "days",
            Self::Weeks => "weeks",
            Self::Months => "months",
            Self::Years => "years",
        }
    }

    /// Returns how many minutes a pixel is.
    fn minutes_per_pixel(self) -> f64 {
        match self {
            Self::Hours => 60.0 / 48.0,
            Self::Days => DAY as f64 / 28.0,
            Self::Weeks => DAY as f64 / 10.0,
            Self::Months => DAY as f64 / 3.0,
            Self::Years => 365.0 * DAY as f64 / 120.0,
        }
    }

    /// Returns the units of the axis's upper and lower bands.
    fn units(self) -> (Unit, Unit) {
        match self {
            Self::Hours => (Unit::Day, Unit::Hour),
            Self::Days => (Unit::Month, Unit::Day),
            Self::Weeks => (Unit::Month, Unit::Week),
            Self::Months => (Unit::Year, Unit::Month),
            Self::Years => (Unit::Decade, Unit::Year),
        }
    }

    /// Returns the minutes a drag moves by.
    fn step(self) -> i64 {
        match self {
            Self::Hours => 15,
            _ => DAY,
        }
    }

    /// Returns the zoom a number of steps nearer (negative) or farther (positive).
    fn stepped(self, steps: i32) -> Self {
        let at = Self::ALL.iter().position(|&zoom| zoom == self).unwrap_or(1) as i32;

        Self::ALL[(at + steps).clamp(0, Self::ALL.len() as i32 - 1) as usize]
    }
}

/// What the user did to an item of a [`Timeline`] by dragging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimelineChange {
    /// Moved it to another time, as long as it was.
    Moved,
    /// Changed when a task starts or ends.
    Resized,
}

/// Payload of the custom event posted when the user moved an item, or changed when a task
/// starts or ends.  Receive it with [`TimelineCallbacks::on_timeline_change`], or with
/// `Engine::on_custom::<TimelineChanged, _>`.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineChanged {
    /// The timeline.
    pub id: WidgetId,
    /// What the user did.
    pub change: TimelineChange,
    /// The item as it now is.
    pub item: TimelineItem,
}

/// Registers timeline callbacks on an [`Engine`].
pub trait TimelineCallbacks<S> {
    /// Registers a callback that runs each time the user moved an item, or changed when a task
    /// starts or ends.  The timeline already holds the change.
    ///
    /// # Arguments
    ///
    /// * `id` - The timeline.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the timeline's ID,
    ///   what the user did, and the item as it now is.
    fn on_timeline_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, TimelineChange, &TimelineItem) + 'static;
}

impl<S: 'static> TimelineCallbacks<S> for Engine<S> {
    /// See [`TimelineCallbacks::on_timeline_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The timeline.
    /// * `callback` - The callback.
    fn on_timeline_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, TimelineChange, &TimelineItem) + 'static,
    {
        self.on_custom::<TimelineChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.change, &changed.item);
            }
        });
    }
}

/// Which part of an item a drag holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    /// The whole item: the drag moves it.
    Body,
    /// A task's start: its left edge.
    Start,
    /// A task's end: its right edge.
    End,
}

/// A press on an item that may become, or is, a drag.
#[derive(Debug, Clone)]
struct Drag {
    /// The item's row.
    index: usize,
    /// The part of the item held.
    grip: Grip,
    /// The point the button went down at.
    pressed: Point,
    /// Whether the pointer has moved far enough to drag.
    moved: bool,
    /// The item as it would be if the button went up now.
    preview: Option<TimelineItem>,
}

/// Rows of tasks and milestones over a zoomable time axis.  See the
/// [module documentation](self).
pub struct Timeline {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The scroll bars.
    parts: PartList,
    /// The rows, top to bottom.
    items: Vec<TimelineItem>,
    /// How much time the chart fits.
    zoom: TimelineZoom,
    /// Whether the user may drag the items.
    editable: bool,
    /// The width of the list of names.
    list: i32,
    /// The date and time marked as now; `None` for the computer's.
    now: Option<(Date, Time)>,
    /// The number of the selected item.
    selected: Option<u64>,
    /// How far the rows are scrolled, in pixels; kept within range when read.
    top: i32,
    /// The minute at the chart's left edge; `None` until the user or the application scrolls,
    /// which starts the axis at the first item.  Kept within range when read.
    left: Option<i64>,
    /// The time shown when the user last dragged an item, which the axis keeps in its range
    /// until scrolled, so that the chart doesn't move when the first or last item does.
    kept: Option<(i64, i64)>,
    /// Whether the user moved the rows' scroll bar since the parts were last synchronized.
    rows_moved: bool,
    /// Whether the user moved the time's scroll bar since the parts were last synchronized.
    time_moved: bool,
    /// The parts of wheel steps not yet scrolled, across and down.
    wheel: (f32, f32),
    /// Where the pointer last was over the timeline, for zooming around it.
    pointer: Option<Point>,
    /// The press or drag in progress.
    drag: Option<Drag>,
}

impl std::fmt::Debug for Timeline {
    /// Writes the timeline's state.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Timeline")
            .field("items", &self.items)
            .field("zoom", &self.zoom)
            .field("editable", &self.editable)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl Default for Timeline {
    /// Creates an empty timeline; see [`Timeline::new`].
    ///
    /// # Returns
    ///
    /// The new timeline.
    fn default() -> Self {
        Self::new()
    }
}

impl Timeline {
    /// Creates an empty timeline, 600 by 300 pixels at the upper left-hand corner of its
    /// parent, as in the mockup.  It takes keyboard focus, zooms to [`TimelineZoom::Days`], and
    /// can't be dragged until made [`editable`](Self::editable).
    ///
    /// # Returns
    ///
    /// The new timeline.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::SCROLL,
        );

        let mut timeline = Self {
            core,
            parts: PartList::new(),
            items: Vec::new(),
            zoom: TimelineZoom::Days,
            editable: false,
            list: LIST,
            now: None,
            selected: None,
            top: 0,
            left: None,
            kept: None,
            rows_moved: false,
            time_moved: false,
            wheel: (0.0, 0.0),
            pointer: None,
            drag: None,
        };

        timeline.set_color(Color::WHITE);
        timeline.set_behavior(Behavior::FOCUSABLE);
        timeline
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The rows and the time scroll in what is left after the list
    /// of names, the axis, and the scroll bars.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts with rows.
    ///
    /// # Arguments
    ///
    /// * `items` - The rows, top to bottom; see [`Timeline::set_items`].
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = TimelineItem>) -> Self {
        self.set_items(items.into_iter().collect());
        self
    }

    /// Starts at a zoom.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom; see [`Timeline::set_zoom`].
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn zoom(mut self, zoom: TimelineZoom) -> Self {
        self.set_zoom(zoom);
        self
    }

    /// Lets the user drag the items, or not.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to let the user move items and resize tasks by dragging.
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn editable(mut self, editable: bool) -> Self {
        self.set_editable(editable);
        self
    }

    /// Sets the width of the list of names at the left.
    ///
    /// # Arguments
    ///
    /// * `width` - The width; see [`Timeline::set_list_width`].
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn list_width(mut self, width: u32) -> Self {
        self.set_list_width(width);
        self
    }

    /// Marks this date and time as now, for an application that shows another time zone or a
    /// fixed time.  Without it the timeline uses the computer's clock each time it is drawn.
    ///
    /// # Arguments
    ///
    /// * `date` - The day.
    /// * `time` - The time of day the line is drawn at.
    ///
    /// # Returns
    ///
    /// The timeline, for chaining.
    #[must_use]
    pub fn now(mut self, date: Date, time: Time) -> Self {
        self.now = Some((date, time));
        self.set_invalidated(true);
        self
    }

    /// Returns the rows.
    ///
    /// # Returns
    ///
    /// The items, top to bottom, with what the user dragged.
    pub fn get_items(&self) -> &[TimelineItem] {
        &self.items
    }

    /// Replaces the rows.  The selection is kept if its item is still there, and a drag in
    /// progress is abandoned.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `items` - The rows, top to bottom.
    pub fn set_items(&mut self, items: Vec<TimelineItem>) {
        self.items = items;
        self.drag = None;

        if !self.items.iter().any(|item| Some(item.id) == self.selected) {
            self.selected = None;
        }

        self.changed();
    }

    /// Returns the zoom.
    ///
    /// # Returns
    ///
    /// The zoom.
    pub fn get_zoom(&self) -> TimelineZoom {
        self.zoom
    }

    /// Zooms in or out, keeping the time at the middle of the chart in place; a timeline not yet
    /// scrolled still starts at its first item.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom.
    pub fn set_zoom(&mut self, zoom: TimelineZoom) {
        if self.left.is_none() {
            self.zoom = zoom;
            self.drag = None;
            self.changed();
            return;
        }

        let middle = self.chart().w as i32 / 2;

        self.zoom_around(zoom, middle);
    }

    /// Returns whether the user may drag the items.
    ///
    /// # Returns
    ///
    /// `true` if dragging moves and resizes them.
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// Lets the user drag the items, or not; turning it off abandons a drag in progress.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to let the user move items and resize tasks by dragging.
    pub fn set_editable(&mut self, editable: bool) {
        self.editable = editable;

        if !editable && self.drag.take().is_some() {
            self.set_invalidated(true);
        }
    }

    /// Returns the width of the list of names.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    pub fn get_list_width(&self) -> u32 {
        self.list as u32
    }

    /// Sets the width of the list of names at the left.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels, kept from 40 to 400.
    pub fn set_list_width(&mut self, width: u32) {
        self.list = (width.min(LIST_RANGE.1 as u32) as i32).max(LIST_RANGE.0);
        self.changed();
    }

    /// Returns the selected item.
    ///
    /// # Returns
    ///
    /// Its number, or `None` when no row is selected.
    pub fn selected(&self) -> Option<u64> {
        self.selected
    }

    /// Selects an item, or none, and scrolls its row into view.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `item` - The item's number, or `None`.
    pub fn select(&mut self, item: Option<u64>) {
        self.selected = item;
        self.reveal();
        self.set_invalidated(true);
    }

    /// Scrolls the time so that a moment is at the chart's left edge, or as near as the items
    /// let it.
    ///
    /// # Arguments
    ///
    /// * `date` - The day.
    /// * `time` - The time of day.
    pub fn scroll_to(&mut self, date: Date, time: Time) {
        self.place(minute_of(date, time));
        self.changed();
    }

    /// Returns where an item is drawn, for example to open a popover or an editor beside it.
    ///
    /// # Arguments
    ///
    /// * `item` - The item's number.
    ///
    /// # Returns
    ///
    /// Its bar or diamond in the timeline's own coordinates, which may be outside the chart when
    /// it is scrolled out of view, or `None` if there is no such item.
    pub fn item_bounds(&self, item: u64) -> Option<Rect> {
        self.items
            .iter()
            .position(|held| held.id == item)
            .map(|index| self.area(index, &self.items[index]))
    }

    /// Repaints, and brings the scroll bars up to date before the next frame.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the width and height as signed numbers.
    fn extent(&self) -> (i32, i32) {
        let extent = self.get_size();
        let most = i32::from(u16::MAX) as u32;

        (extent.w.min(most) as i32, extent.h.min(most) as i32)
    }

    /// Returns the chart: the rows right of the list and under the axis, inside the scroll
    /// bars.
    fn chart(&self) -> Rect {
        let (width, height) = self.extent();
        let bar = DEFAULT_THICKNESS as i32;
        let x = self.list + 1;
        let y = HEAD + 1;

        Rect::new(
            x,
            y,
            (width - bar - x).max(0) as u32,
            (height - bar - y).max(0) as u32,
        )
    }

    /// Returns the minutes a pixel is at the zoom.
    fn scale(&self) -> f64 {
        self.zoom.minutes_per_pixel()
    }

    /// Returns the minute marked as now.
    fn current(&self) -> i64 {
        match self.now {
            Some((date, time)) => minute_of(date, time),
            None => {
                let now = chrono::Local::now().naive_local();

                now.and_utc().timestamp().div_euclid(60)
            }
        }
    }

    /// Returns the time the axis can scroll over: the items and now, with a margin each side,
    /// and the time shown, so that an item dragged or changed doesn't scroll the chart.
    fn range(&self) -> (i64, i64) {
        let now = self.current();
        let first = self
            .items
            .iter()
            .map(|item| item.start)
            .min()
            .unwrap_or(now);
        let last = self.items.iter().map(|item| item.end).max().unwrap_or(now);
        let margin = (MARGIN * self.scale()).round() as i64;
        let (first, last) = (first.min(now) - margin, last.max(now) + margin);

        match self.kept {
            Some((from, to)) => (first.min(from), last.max(to)),
            None => (first, last),
        }
    }

    /// Returns the minutes the chart shows across.
    fn shown(&self) -> i64 {
        (f64::from(self.chart().w) * self.scale()).round() as i64
    }

    /// Returns the farthest the time scrolls to the right: the minute at the left edge.
    fn max_left(&self) -> i64 {
        let (first, last) = self.range();

        (last - self.shown()).max(first)
    }

    /// Returns the minute at the chart's left edge, within range.
    fn left(&self) -> i64 {
        let (first, _) = self.range();
        let first_item = self.items.iter().map(|item| item.start).min();
        let start = first_item.map_or(first, |start| {
            start - (MARGIN * self.scale()).round() as i64
        });

        self.left.unwrap_or(start).clamp(first, self.max_left())
    }

    /// Returns the farthest the rows scroll down, in pixels.
    fn max_top(&self) -> i32 {
        (self.items.len() as i32 * ROW - self.chart().h as i32).max(0)
    }

    /// Returns how far the rows are scrolled, within range.
    fn top(&self) -> i32 {
        self.top.clamp(0, self.max_top())
    }

    /// Returns the x of a minute, in the timeline's coordinates.
    fn x_of(&self, minute: i64) -> i32 {
        let pixels = ((minute - self.left()) as f64 / self.scale()).round();

        self.chart().x + pixels.clamp(-1_000_000.0, 1_000_000.0) as i32
    }

    /// Returns the y of the top of a row, in the timeline's coordinates.
    fn row_top(&self, index: usize) -> i32 {
        self.chart().y + index as i32 * ROW - self.top()
    }

    /// Returns the row under a y, if there is one.
    fn row_at(&self, y: i32) -> Option<usize> {
        let chart = self.chart();

        if y < chart.y || y >= chart.y + chart.h as i32 {
            return None;
        }

        let row = (y - chart.y + self.top()) / ROW;

        (row >= 0 && (row as usize) < self.items.len()).then_some(row as usize)
    }

    /// Returns where an item of a row is drawn: a task's bar, or a milestone's diamond.
    fn area(&self, index: usize, item: &TimelineItem) -> Rect {
        let top = self.row_top(index);

        if item.milestone {
            let x = self.x_of(item.start);

            Rect::new(
                x - DIAMOND,
                top + ROW / 2 - DIAMOND,
                (2 * DIAMOND + 1) as u32,
                (2 * DIAMOND + 1) as u32,
            )
        } else {
            let from = self.x_of(item.start);
            let to = self.x_of(item.end).max(from + 3);

            Rect::new(from, top + (ROW - BAR) / 2, (to - from) as u32, BAR as u32)
        }
    }

    /// Returns the row of the item with a number.
    fn index_of(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    /// Scrolls the rows so that the selected row is in view.
    fn reveal(&mut self) {
        let Some(index) = self.selected.and_then(|id| self.index_of(id)) else {
            return;
        };
        let height = self.chart().h as i32;
        let at = index as i32 * ROW;
        let top = self.top();

        if at < top {
            self.top = at;
        } else if at + ROW > top + height {
            self.top = at + ROW - height;
        }

        self.changed();
    }

    /// Zooms, keeping the minute at a distance from the chart's left edge in place.
    fn zoom_around(&mut self, zoom: TimelineZoom, pixels: i32) {
        let anchor = self.left() + (f64::from(pixels) * self.scale()).round() as i64;

        self.zoom = zoom;
        self.drag = None;
        self.place(anchor - (f64::from(pixels) * self.scale()).round() as i64);
        self.changed();
    }

    /// Scrolls the time so that a minute is at the chart's left edge, or as near as the range
    /// lets it.
    fn place(&mut self, minute: i64) {
        self.kept = None;
        self.left = Some(minute);
        self.left = Some(self.left());
    }

    /// Scrolls the time by some pixels.  Returns whether it moved.
    fn scroll_across(&mut self, pixels: i32) -> bool {
        let before = self.left();

        self.place(before + (f64::from(pixels) * self.scale()).round() as i64);

        if self.left() == before {
            return false;
        }

        self.changed();
        true
    }

    /// Scrolls the rows by some pixels.  Returns whether they moved.
    fn scroll_down(&mut self, pixels: i32) -> bool {
        let before = self.top();

        self.top = (before + pixels).clamp(0, self.max_top());

        if self.top == before {
            return false;
        }

        self.changed();
        true
    }

    /// Selects an item for the user, or none, and announces a change.
    fn choose(&mut self, item: Option<u64>, ctx: &mut EventCtx) {
        if self.selected != item {
            self.selected = item;
            self.reveal();
            self.set_invalidated(true);
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Handles the left button going down: selects a row and, over an item of an editable
    /// timeline, holds it.
    fn press(&mut self, at: Point, ctx: &mut EventCtx) -> Propagation {
        let Some(index) = self.row_at(at.y) else {
            return Propagation::Continue;
        };

        self.choose(Some(self.items[index].id), ctx);

        let area = self.area(index, &self.items[index]);
        let chart = self.chart();
        let inside = at.x >= chart.x && at.x < chart.x + chart.w as i32;
        let over = at.x >= area.x - 2 && at.x < area.x + area.w as i32 + 2;

        if self.editable && inside && over {
            self.drag = Some(Drag {
                index,
                grip: self.grip(index, area, at),
                pressed: at,
                moved: false,
                preview: None,
            });
        }

        Propagation::Stop
    }

    /// Returns the part of an item a press at a point holds.
    fn grip(&self, index: usize, area: Rect, at: Point) -> Grip {
        if self.items[index].milestone || (area.w as i32) <= 3 * GRIP {
            return Grip::Body;
        }

        if at.x < area.x + GRIP {
            Grip::Start
        } else if at.x >= area.x + area.w as i32 - GRIP {
            Grip::End
        } else {
            Grip::Body
        }
    }

    /// Returns an item as a drag would leave it.
    fn dragged(&self, drag: &Drag, at: Point) -> TimelineItem {
        let origin = &self.items[drag.index];
        let step = self.zoom.step();
        let minutes = f64::from(at.x - drag.pressed.x) * self.scale();
        let moved = (minutes / step as f64).round() as i64 * step;
        // A task is never shorter than a step, unless it already was.
        let least = step.min(origin.end - origin.start);
        let mut item = origin.clone();

        match drag.grip {
            Grip::Body => {
                item.start += moved;
                item.end += moved;
            }
            Grip::Start => item.start = (origin.start + moved).min(origin.end - least),
            Grip::End => item.end = (origin.end + moved).max(origin.start + least),
        }

        item
    }

    /// Follows the pointer while the button is down.
    fn follow(&mut self, at: Point) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };

        drag.moved |=
            (at.x - drag.pressed.x).abs() >= SLACK || (at.y - drag.pressed.y).abs() >= SLACK;

        if drag.moved {
            let preview = Some(self.dragged(&drag, at));

            if preview != drag.preview {
                drag.preview = preview;
                self.set_invalidated(true);
            }
        }

        self.drag = Some(drag);
    }

    /// Ends a drag: keeps what was dragged and announces it.
    fn release(&mut self, ctx: &mut EventCtx) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        self.set_invalidated(true);

        let Some(item) = drag.preview else {
            return;
        };

        if item == self.items[drag.index] {
            return;
        }

        let change = match drag.grip {
            Grip::Body => TimelineChange::Moved,
            _ => TimelineChange::Resized,
        };

        // The axis stays where it is, even when the first or last item moves.
        let left = self.left();

        self.left = Some(left);
        self.kept = Some((left, left + self.shown()));
        self.items[drag.index] = item.clone();
        self.changed();
        ctx.post(
            EventTarget::ApplicationOnly,
            TimelineChanged {
                id: self.get_id(),
                change,
                item,
            },
        );
    }

    /// Handles a wheel step: zooms with Ctrl, scrolls the time with Shift or sideways, and
    /// otherwise scrolls the rows.  Returns whether anything moved.
    fn on_wheel(&mut self, across: f32, down: f32, modifiers: Modifiers) -> bool {
        if modifiers.contains(Modifiers::CTRL) {
            if down == 0.0 {
                return false;
            }

            let chart = self.chart();
            let pixels = self
                .pointer
                .map(|at| at.x - chart.x)
                .filter(|&x| x >= 0 && x < chart.w as i32)
                .unwrap_or(chart.w as i32 / 2);
            let zoom = self.zoom.stepped(if down > 0.0 { -1 } else { 1 });

            if zoom == self.zoom {
                return false;
            }

            self.zoom_around(zoom, pixels);
            return true;
        }

        let (across, down) = if modifiers.contains(Modifiers::SHIFT) && across == 0.0 {
            (-down, 0.0)
        } else {
            (across, down)
        };

        self.wheel.0 += across * ROW as f32 * 2.0;
        self.wheel.1 += -down * ROW as f32;

        let whole = (self.wheel.0.trunc(), self.wheel.1.trunc());

        self.wheel.0 -= whole.0;
        self.wheel.1 -= whole.1;

        let sideways = whole.0 != 0.0 && self.scroll_across(whole.0 as i32);
        let downward = whole.1 != 0.0 && self.scroll_down(whole.1 as i32);

        sideways || downward
    }

    /// Handles a key press: the keys that select, scroll, and zoom.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let middle = self.chart().w as i32 / 2;
        let page = (self.chart().w as i32 / 4).max(1);

        match key {
            Key::Escape if self.drag.is_some() => {
                self.drag = None;
                self.set_invalidated(true);
            }
            Key::Up | Key::Down if !self.items.is_empty() => {
                let last = self.items.len() - 1;
                let at = self.selected.and_then(|id| self.index_of(id));
                let next = match (at, key) {
                    (Some(at), Key::Down) => (at + 1).min(last),
                    (Some(at), _) => at.saturating_sub(1),
                    (None, Key::Down) => 0,
                    (None, _) => last,
                };

                self.choose(Some(self.items[next].id), ctx);
            }
            Key::Left => {
                self.scroll_across(-page);
            }
            Key::Right => {
                self.scroll_across(page);
            }
            Key::Home => {
                self.place(self.current() - (f64::from(middle) * self.scale()) as i64);
                self.changed();
            }
            Key::Char('+' | '=') => self.zoom_around(self.zoom.stepped(-1), middle),
            Key::Char('-') => self.zoom_around(self.zoom.stepped(1), middle),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns the font the timeline's sizes and bold face are made from.
    fn font(&self) -> Font {
        self.style().font.as_ref().map_or_else(
            || Font::default().with_size(FONT_SIZE),
            |style| style.font.clone(),
        )
    }

    /// Draws the two bands of the time axis over the chart, and the grid's lines down it.
    fn paint_axis(&self, pen: &mut Pen<'_>) {
        let chart = self.chart();
        let right = chart.x + chart.w as i32;
        let bottom = chart.y + chart.h as i32;
        let (upper, lower) = self.zoom.units();
        let from = self.left();
        let to = from + self.shown() + 1;
        let first = locale::current().first_weekday();

        pen.clip(Some(Rect::new(chart.x, 0, chart.w, bottom.max(0) as u32)));

        for start in starts(lower, from, to, first) {
            let x = self.x_of(start);
            let next = self.x_of(next_start(lower, start));

            pen.fill(x, BAND, 1, bottom - BAND, RULE);
            pen.text(
                Rect::new(x + 1, BAND, (next - x - 1).max(0) as u32, BAND as u32),
                3,
                false,
                SOFT,
                TextJustify::Center,
                &axis::label(lower, start, false),
            );
        }

        for start in starts(upper, from, to, first) {
            let x = self.x_of(start);
            let next = self.x_of(next_start(upper, start)).min(right);
            // The name of a unit that started before the chart stays at its left edge.
            let shown = x.max(chart.x);

            pen.fill(x, 0, 1, BAND, SOFT);
            pen.fill(x, HEAD, 1, bottom - HEAD, SOFT);
            pen.text(
                Rect::new(shown + 4, 0, (next - shown - 6).max(0) as u32, BAND as u32),
                2,
                true,
                pen.ink,
                TextJustify::Left,
                &axis::label(upper, start, true),
            );
        }

        pen.fill(chart.x, BAND, chart.w as i32, 1, RULE);
        pen.clip(None);
    }

    /// Draws the rows of the chart: their lines, the line at now, the bars and diamonds, and the
    /// arrows between them.
    fn paint_chart(&self, pen: &mut Pen<'_>) {
        let chart = self.chart();
        let bottom = chart.y + chart.h as i32;
        let held = self.drag.as_ref().filter(|drag| drag.moved);

        pen.clip(Some(chart));

        for index in 0..self.items.len() {
            let line = self.row_top(index) + ROW - 1;

            if line >= chart.y && line < bottom {
                pen.fill(chart.x, line, chart.w as i32, 1, RULE);
            }
        }

        let now = self.x_of(self.current());

        pen.fill(now - 1, chart.y, 2, chart.h as i32, pen.ink);

        for (index, item) in self.items.iter().enumerate() {
            let top = self.row_top(index);

            if top + ROW <= chart.y || top >= bottom {
                continue;
            }

            let tone = if Some(item.id) == self.selected {
                Tone::Selected
            } else {
                Tone::Plain
            };

            self.paint_item(pen, index, item, tone);

            if held.is_some_and(|drag| drag.index == index) {
                pen.wash(self.area(index, item));
            }
        }

        self.paint_arrows(pen);

        if let Some((index, preview)) =
            held.and_then(|drag| drag.preview.as_ref().map(|item| (drag.index, item)))
        {
            self.paint_item(pen, index, preview, Tone::Ghost);
        }

        pen.clip(None);

        // The mark at the top of the line at now, in the axis's lower band.
        if now >= chart.x && now < chart.x + chart.w as i32 {
            pen.fill(now - 3, HEAD - 6, 6, 6, pen.ink);
        }
    }

    /// Draws one item: a task's bar with its progress and the share done beside it, or a
    /// milestone's diamond with its date beside it.
    fn paint_item(&self, pen: &mut Pen<'_>, index: usize, item: &TimelineItem, tone: Tone) {
        let area = self.area(index, item);
        let (x, y, width, height) = (area.x, area.y, area.w as i32, area.h as i32);
        let note = Rect::new(x + width + 6, self.row_top(index), 120, ROW as u32);

        if item.milestone {
            let (cx, cy) = (x + DIAMOND, y + DIAMOND);
            let (outer, inner) = match tone {
                Tone::Plain => (pen.ink, None),
                Tone::Selected => (pen.ink, Some(pen.paper)),
                Tone::Ghost => (SOFT, Some(PAPER)),
            };

            pen.diamond(cx, cy, DIAMOND, outer);

            if let Some(inner) = inner {
                pen.diamond(cx, cy, DIAMOND - 3, inner);
            }

            let (date, _) = moment_of(item.start);
            let written = locale::current().format_date(date.year(), date.month(), date.day());

            pen.text(note, 3, false, SOFT, TextJustify::Left, &written);
            return;
        }

        let done = ((width - 2) as f32 * item.progress).round() as i32;

        match tone {
            Tone::Plain => {
                pen.fill(x, y, width, height, PAPER);
                pen.fill(x + 1, y + 1, done, height - 2, pen.ink);
            }
            Tone::Selected => {
                pen.fill(x, y, width, height, pen.ink);
                pen.fill(x + 1, y + 1, done, height - 2, RULE);
            }
            Tone::Ghost => {
                pen.fill(x, y, width, height, pen.paper);

                if width > 2 {
                    pen.dither(Rect::new(
                        x + 1,
                        y + 1,
                        (width - 2) as u32,
                        (height - 2) as u32,
                    ));
                }
            }
        }

        pen.outline(area, pen.ink);

        if tone != Tone::Ghost {
            let share = format!("{}%", (item.progress * 100.0).round() as i32);

            pen.text(note, 3, false, SOFT, TextJustify::Left, &share);
        }
    }

    /// Draws an arrow from the end of each item to the start of each item that waits for it:
    /// out of the end, down to the row, and into the start, going around when the start is
    /// before the end.
    fn paint_arrows(&self, pen: &mut Pen<'_>) {
        for (index, item) in self.items.iter().enumerate() {
            for &before in &item.after {
                let Some(from) = self.index_of(before) else {
                    continue;
                };
                let source = self.area(from, &self.items[from]);
                let target = self.area(index, item);
                let (sx, sy) = (source.x + source.w as i32, self.row_top(from) + ROW / 2);
                let (ex, ey) = (target.x, self.row_top(index) + ROW / 2);
                let out = sx + ELBOW;
                let path = if out <= ex - ELBOW {
                    vec![point(sx, sy), point(out, sy), point(out, ey), point(ex, ey)]
                } else {
                    // Around: between the rows, then back to before the start.
                    let between = if ey > sy {
                        self.row_top(from) + ROW - 1
                    } else {
                        self.row_top(from)
                    };
                    let back = ex - ELBOW;

                    vec![
                        point(sx, sy),
                        point(out, sy),
                        point(out, between),
                        point(back, between),
                        point(back, ey),
                        point(ex, ey),
                    ]
                };

                for pair in path.windows(2) {
                    pen.segment(pair[0], pair[1]);
                }

                pen.head(ex - 1, ey);
            }
        }
    }

    /// Draws the list of names at the left, with the selected row inverted.
    fn paint_list(&self, pen: &mut Pen<'_>) {
        let chart = self.chart();
        let bottom = chart.y + chart.h as i32;
        let width = self.list;

        pen.text(
            Rect::new(6, BAND, (width - 8).max(0) as u32, BAND as u32),
            2,
            true,
            pen.ink,
            TextJustify::Left,
            "Task",
        );
        pen.clip(Some(Rect::new(0, chart.y, width as u32, chart.h)));

        for (index, item) in self.items.iter().enumerate() {
            let top = self.row_top(index);

            if top + ROW <= chart.y || top >= bottom {
                continue;
            }

            let color = if Some(item.id) == self.selected {
                pen.fill(0, top, width, ROW - 1, pen.ink);
                pen.paper
            } else {
                pen.ink
            };

            pen.fill(0, top + ROW - 1, width, 1, RULE);
            pen.text(
                Rect::new(6, top, (width - 10).max(0) as u32, (ROW - 1) as u32),
                0,
                false,
                color,
                TextJustify::Left,
                &item.name,
            );
        }

        pen.clip(None);
    }
}

/// How an item is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// Gray, with the share done in black; a milestone black.
    Plain,
    /// Inverted; a milestone hollow.
    Selected,
    /// Dithered: where a drag would leave the item.
    Ghost,
}

/// Draws the timeline's shapes.
struct Pen<'a> {
    /// The painter, targeting the timeline.
    p: &'a mut dyn Painter,
    /// The color of text, borders, and what is inverted.
    ink: Color,
    /// The background.
    paper: Color,
    /// The names' font; the other sizes are made from it.
    font: Font,
}

impl Pen<'_> {
    /// Fills a rectangle; one with no width or height draws nothing.
    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        if width > 0 && height > 0 {
            self.p
                .fill_rect(Rect::new(x, y, width as u32, height as u32), color);
        }
    }

    /// Draws a rectangle's one-pixel outline.
    fn outline(&mut self, area: Rect, color: Color) {
        if area.w > 0 && area.h > 0 {
            self.p.rect(area, color);
        }
    }

    /// Draws white over every other pixel of a rectangle.
    fn wash(&mut self, area: Rect) {
        self.p.wash(area, self.paper);
    }

    /// Fills a rectangle with the background and gray in a checkerboard.
    fn dither(&mut self, area: Rect) {
        self.p.dither(area, self.paper, RULE);
    }

    /// Limits drawing to a rectangle, or to the whole timeline again.
    fn clip(&mut self, area: Option<Rect>) {
        self.p.clip(area);
    }

    /// Draws a straight line across or down, one pixel wide, in the ink.
    fn segment(&mut self, from: Point, to: Point) {
        let (left, right) = (from.x.min(to.x), from.x.max(to.x));
        let (top, bottom) = (from.y.min(to.y), from.y.max(to.y));

        self.fill(left, top, right - left + 1, bottom - top + 1, self.ink);
    }

    /// Draws an arrowhead pointing right, its point at a pixel.
    fn head(&mut self, x: i32, y: i32) {
        for step in 0..4 {
            self.fill(x - step, y - step, 1, 2 * step + 1, self.ink);
        }
    }

    /// Fills a diamond: a square on its point.
    fn diamond(&mut self, cx: i32, cy: i32, half: i32, color: Color) {
        for dy in -half..=half {
            let across = half - dy.abs();

            self.fill(cx - across, cy + dy, 2 * across + 1, 1, color);
        }
    }

    /// Draws one line of text, cut with an ellipsis where it doesn't fit.
    ///
    /// # Arguments
    ///
    /// * `area` - Where to draw it.
    /// * `smaller` - How many sizes smaller than the names it is.
    /// * `bold` - Whether it is bold.
    /// * `color` - Its color.
    /// * `justify` - Where in the area it goes.
    /// * `text` - The text.
    fn text(
        &mut self,
        area: Rect,
        smaller: u16,
        bold: bool,
        color: Color,
        justify: TextJustify,
        text: &str,
    ) {
        if area.w == 0 || area.h == 0 {
            return;
        }

        let size = self.font.size().saturating_sub(smaller).max(1);
        let font = if bold {
            self.font.with_size(size).with_style(FontStyle::BOLD)
        } else {
            self.font.with_size(size)
        };

        paint::text(
            self.p,
            area,
            &TextStyle::new(font, color, justify),
            color,
            text,
            Truncate::End,
        );
    }
}

impl Widget for Timeline {
    /// Returns the timeline's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the timeline's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the timeline and, before the next frame, its scroll bars.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the timeline, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.drag = None;
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("zoom", self.zoom.name()));
        list.push(Property::bool("editable", self.editable));
        list.push(Property::int("list_width", i64::from(self.list)));
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind, out of range, or not one of the names allowed.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "zoom" => {
                let text = expect_text(name, value)?;
                let zoom = TimelineZoom::ALL
                    .into_iter()
                    .find(|zoom| zoom.name().eq_ignore_ascii_case(text.trim()))
                    .ok_or_else(|| {
                        Error::property(name, "must be hours, days, weeks, months, or years")
                    })?;

                track(self, |w| w.set_zoom(zoom))
            }
            "editable" => {
                let editable = expect_bool(name, value)?;

                track(self, |w| w.set_editable(editable))
            }
            "list_width" => {
                let (least, most) = LIST_RANGE;
                let width = u32::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|width| (least as u32..=most as u32).contains(width))
                    .ok_or_else(|| Error::property(name, "must be from 40 to 400"))?;

                track(self, |w| w.set_list_width(width))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the number of rows and the selected row's name.
    fn accessibility(&self) -> AccessInfo {
        let rows = match self.items.len() {
            1 => "1 row".to_string(),
            count => format!("{count} rows"),
        };
        let value = match self.selected.and_then(|id| self.index_of(id)) {
            Some(index) => format!("{rows}, {} selected", self.items[index].name),
            None => rows,
        };

        AccessInfo::of(self, Role::Group)
            .with_value(value)
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the list of names, the time axis, and the chart; the scroll bars draw themselves.
    /// Colors set with [`Widget::set_style`] override the background, the text, borders and
    /// what is inverted (`foreground`), and the font.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the timeline.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let (width, height) = self.extent();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(self.get_color());

        paint::fill(p, paper);

        let mut pen = Pen {
            p,
            ink,
            paper,
            font: self.font(),
        };

        self.paint_axis(&mut pen);
        self.paint_chart(&mut pen);
        self.paint_list(&mut pen);
        pen.fill(0, HEAD, width, 1, ink);
        pen.fill(self.list, 0, 1, height, ink);

        paint::border(p, self.get_size(), ink, 1);
    }

    /// Selects, drags, scrolls, zooms, and moves with the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the timeline.
    /// * `ctx` - Posts and emits the events, and gives the timeline's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses, drags, wheel steps, and keys it handles;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            self.drag = None;
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let at = local(position);

                self.pointer = Some(at);
                self.press(at, ctx)
            }
            Event::PointerMoved { position, .. } => {
                let at = local(position);

                self.pointer = Some(at);

                if self.drag.is_none() {
                    return Propagation::Continue;
                }

                self.follow(at);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.drag.is_some() => {
                let at = local(position);

                self.follow(at);
                self.release(ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                if self.on_wheel(precise.x, precise.y, ctx.modifiers()) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the timeline as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the timeline as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Timeline {
    /// Creates the scroll bars of the rows and of the time.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("rows", ScrollBar::vertical());
        parts.add("time", ScrollBar::horizontal());
    }

    /// Returns the timeline's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the timeline's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Puts the rows' scroll bar at the right of the chart and the time's under it.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let chart = self.chart();
        let bar = DEFAULT_THICKNESS;
        let places = [
            (
                "rows",
                Rect::new(chart.x + chart.w as i32, HEAD, bar, chart.h + 1),
            ),
            (
                "time",
                Rect::new(self.list, chart.y + chart.h as i32, chart.w + 1, bar),
            ),
        ];

        places
            .into_iter()
            .filter_map(|(name, area)| self.parts.get(name).map(|id| (id, area)))
            .collect()
    }

    /// Notes that the user moved a scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() || !matches!(event, Event::ValueChanged { .. }) {
            return;
        }

        match self.parts.name_of(part) {
            Some("rows") => self.rows_moved = true,
            Some("time") => self.time_moved = true,
            _ => return,
        }

        self.request_arrange_parts();
    }

    /// Follows a scroll bar the user moved, then brings both up to date with what the chart
    /// shows.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: changes are announced as soon as they happen.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let enabled = self.is_enabled();

        if let Some(id) = self.parts.get("rows") {
            let most = self.max_top();

            if std::mem::take(&mut self.rows_moved)
                && let Some(bar) = cache.get_as::<ScrollBar>(id)
            {
                self.top = (bar.get_value() * f64::from(most)).round() as i32;
                self.set_invalidated(true);
            }

            let top = self.top();

            if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
                if bar.is_enabled() != enabled {
                    bar.set_enabled(enabled);
                }

                bar.set_proportion(
                    f64::from(self.chart().h),
                    f64::from(self.items.len() as i32 * ROW),
                );

                if most == 0 {
                    bar.set_step(0.0);
                    bar.set_value(0.0);
                } else {
                    bar.set_step(f64::from(ROW) / f64::from(most));

                    if (bar.get_value() * f64::from(most)).round() as i32 != top {
                        bar.set_value(f64::from(top) / f64::from(most));
                    }
                }
            }
        }

        if let Some(id) = self.parts.get("time") {
            let (first, last) = self.range();
            let most = (self.max_left() - first) as f64;

            if std::mem::take(&mut self.time_moved)
                && let Some(bar) = cache.get_as::<ScrollBar>(id)
            {
                self.place(first + (bar.get_value() * most).round() as i64);
                self.set_invalidated(true);
            }

            let left = (self.left() - first) as f64;
            let shown = self.shown() as f64;

            if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
                if bar.is_enabled() != enabled {
                    bar.set_enabled(enabled);
                }

                bar.set_proportion(shown, ((last - first) as f64).max(shown));

                if most <= 0.0 {
                    bar.set_step(0.0);
                    bar.set_value(0.0);
                } else {
                    bar.set_step((shown / 4.0 / most).min(1.0));

                    if ((bar.get_value() * most).round() - left).abs() >= 1.0 {
                        bar.set_value(left / most);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moment of November 2026.
    fn november(day: u8, hour: u8) -> (Date, Time) {
        (
            Date::new(2026, 11, day).unwrap(),
            Time::new(hour, 0, 0).unwrap(),
        )
    }

    #[test]
    fn a_task_never_ends_before_it_starts() {
        let task = TimelineItem::task(1, "Backwards", november(10, 0), november(9, 0));

        assert_eq!(task.start(), task.end());
        assert!(!task.is_milestone());
    }

    #[test]
    fn progress_is_kept_from_nothing_to_all() {
        let task = || TimelineItem::task(1, "Work", november(2, 0), november(6, 0));

        assert_eq!(task().progress(1.5).get_progress(), 1.0);
        assert_eq!(task().progress(-1.0).get_progress(), 0.0);
        assert_eq!(task().progress(f32::NAN).get_progress(), 0.0);
    }

    #[test]
    fn an_item_waits_for_each_other_item_once_and_never_for_itself() {
        let item = TimelineItem::milestone(3, "Review", november(20, 0))
            .after(1)
            .after(1)
            .after(3)
            .after(2);

        assert_eq!(item.dependencies(), &[1, 2]);
    }

    #[test]
    fn zooming_steps_through_the_levels_and_stops_at_the_ends() {
        assert_eq!(TimelineZoom::Days.stepped(-1), TimelineZoom::Hours);
        assert_eq!(TimelineZoom::Hours.stepped(-1), TimelineZoom::Hours);
        assert_eq!(TimelineZoom::Months.stepped(1), TimelineZoom::Years);
        assert_eq!(TimelineZoom::Years.stepped(5), TimelineZoom::Years);
    }

    #[test]
    fn each_zoom_is_farther_than_the_one_before() {
        let scales: Vec<f64> = TimelineZoom::ALL
            .iter()
            .map(|zoom| zoom.minutes_per_pixel())
            .collect();

        assert!(scales.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
