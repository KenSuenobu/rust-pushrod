// Activity List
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

//! # Activity list
//!
//! Rows of jobs with live progress, for transfer queues, file operations, and builds: each row
//! has an icon, a title, a detail line, a progress bar (determinate or busy), the speed and time
//! left, and the Pause, Resume, Cancel, and Retry buttons its job allows.
//!
//! ```text
//!   ┌──────────────────────────────────────────────┬─┐
//!   │ Running (1)                                  │▲│  a header for each group with rows
//!   │ ▲ report.pdf                 [Pause][Cancel] │█│
//!   │   34 MB of 85 MB  4.2 MB/s · 2 min left      │ │
//!   │   [██████░░░░░░░░░░░░░░░]                    │ │
//!   │ Failed (1)                          [Clear]  │ │  Done and Failed can be cleared
//!   │ ▲ backup.tar                         [Retry] │ │
//!   │   ■ Failed: Connection reset by peer         │▼│  the reason in place of the bar
//!   └──────────────────────────────────────────────┴─┘
//! ```
//!
//! - **The model** is an [`ActivityModel`] the application shares with the list.  It is `Clone`,
//!   `Send`, and `Sync`: any thread adds jobs ([`ActivityModel::add`]), reports progress
//!   ([`ActivityModel::set_progress`]), and moves them between states
//!   ([`ActivityModel::set_state`], [`ActivityModel::fail`]).  [`ActivityModel::connect`] gives
//!   it the engine's `Sender`, so a change on any thread wakes the run loop; many changes in one
//!   frame wake it once.
//! - **Groups**: rows are grouped by state under the headers **Running** (with paused jobs),
//!   **Waiting**, **Done** (with cancelled jobs), and **Failed**; an empty group is not shown.
//!   The Done and Failed headers have a **Clear** button that removes their rows from the model
//!   and posts [`RowsCleared`].
//! - **Buttons**: Pause and Cancel while running, Resume and Cancel while paused, Cancel while
//!   waiting, Retry once failed or cancelled; [`Job::pausable`] and [`Job::retryable`] take Pause
//!   and Retry away.  A button never changes the job: it leaves a request in the model, which a
//!   worker takes with [`ActivityModel::take_request`], and posts [`JobRequested`].
//! - **Keyboard**: Up, Down, Home, End, PageUp, and PageDown select a row; Space pauses or
//!   resumes it, Delete cancels it, and Return retries it.
//! - **Live**: the list copies the rows only when the model changed, and draws only the rows in
//!   view, so 1,000 rows updating at once stay smooth.  While a job is unfinished it also looks
//!   at the model on each animation tick, which moves the busy bars.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Waiting
//!     Waiting --> Running
//!     Running --> Paused: Pause
//!     Paused --> Running: Resume
//!     Running --> Done
//!     Running --> Failed
//!     Waiting --> Cancelled: Cancel
//!     Running --> Cancelled: Cancel
//!     Paused --> Cancelled: Cancel
//!     Failed --> Waiting: Retry
//!     Cancelled --> Waiting: Retry
//! ```
//!
//! The application makes each move: the list only asks.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::activity_list::{
//!     ActivityList, ActivityListCallbacks, ActivityModel, Job, JobRequest, JobState,
//! };
//!
//! let mut engine: Engine<Vec<JobRequest>> = Engine::new(size(480, 320), 30);
//! let model = ActivityModel::new();
//!
//! model.connect(engine.sender());
//!
//! let list = engine.add_widget(ActivityList::new(model.clone()).size(440, 280));
//!
//! engine.on_job_request(list, |asked, _ui, _id, _job, request| asked.push(request));
//!
//! let job = model.add(Job::new("report.pdf").detail("34 MB of 85 MB"));
//! let worker = model.clone();
//!
//! std::thread::spawn(move || {
//!     worker.set_state(job, JobState::Running);
//!     worker.set_progress(job, Some(0.4), "4.2 MB/s", None);
//! })
//! .join()
//! .unwrap();
//!
//! assert_eq!(model.get(job).unwrap().state, JobState::Running);
//! ```

mod model;

use std::time::Duration;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::resource::image_list;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::progress_bar::SWEEP;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

pub use model::{ActivityModel, Job, JobGroup, JobId, JobRequest, JobState};

use model::ModelChanged;

/// The height of a group's header, in pixels.
pub const HEADER_HEIGHT: u32 = 22;

/// The height of a job's row, in pixels.
pub const ROW_HEIGHT: u32 = 52;

/// The width of a row's buttons, in pixels.
pub const BUTTON_WIDTH: u32 = 56;

/// The height of a row's buttons, in pixels.
const BUTTON_HEIGHT: u32 = 20;

/// The text color on a white background.
const INK: Color = Color::BLACK;

/// The color of a row's detail and status text.
const SOFT: Color = Color::RGB(90, 90, 90);

/// The color of the detail and status text on a selected row.
const SOFT_INVERTED: Color = Color::RGB(200, 200, 200);

/// The fill of a group's header.
const HEADER_FILL: Color = Color::RGB(236, 236, 236);

/// The color of the rule between rows.
const RULE: Color = Color::RGB(200, 200, 200);

/// The width of the frame around the rows, in pixels.
const FRAME: u32 = 1;

/// The space between a row's edges and what it holds, in pixels.
const PAD: u32 = 8;

/// Where a row's text starts, after the icon.
const TEXT_X: u32 = 32;

/// The width and height of a row's icon.
const ICON_SIDE: u32 = 16;

/// The space between two buttons of a row.
const BUTTON_GAP: u32 = 6;

/// The space between a row's text and its first button.
const TEXT_GAP: u32 = 10;

/// The width of a header's Clear button.
const CLEAR_WIDTH: u32 = 50;

/// The height of a header's Clear button.
const CLEAR_HEIGHT: u32 = 16;

/// The height of a row's progress bar.
const BAR_HEIGHT: u32 = 10;

/// The width of the busy bar's moving block.
const BUSY_BLOCK: u32 = 40;

/// How many pixels one wheel step scrolls.
const WHEEL_STEP: f32 = 40.0;

/// The size of a list made by [`ActivityList::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 440, h: 300 };

/// The events an activity list emits, for the registry.
pub const ACTIVITY_LIST_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "JobRequested",
        "A row's Pause, Resume, Cancel, or Retry button was used.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("job", "JobId"),
            PayloadField::new("request", "JobRequest"),
        ],
    )
    .default_event()
    .with_callback("on_job_request"),
    EventInfo::new(
        "RowsCleared",
        "A group's Clear button removed its finished rows from the model.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("group", "JobGroup"),
            PayloadField::new("jobs", "Vec<JobId>"),
        ],
    ),
];

/// Payload of the custom event posted when a row's button, or its key, asks something of a job.
/// Receive it with [`ActivityListCallbacks::on_job_request`], or with
/// `Engine::on_custom::<JobRequested, _>`.  The same request is left in the model for
/// [`ActivityModel::take_request`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobRequested {
    /// The activity list.
    pub id: WidgetId,
    /// The job.
    pub job: JobId,
    /// What was asked.
    pub request: JobRequest,
}

/// Payload of the custom event posted when a group's Clear button removed its finished rows from
/// the model.  Receive it with `Engine::on_custom::<RowsCleared, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowsCleared {
    /// The activity list.
    pub id: WidgetId,
    /// The group cleared: [`JobGroup::Done`] or [`JobGroup::Failed`].
    pub group: JobGroup,
    /// The jobs removed, in order.
    pub jobs: Vec<JobId>,
}

/// A row of the list.
#[derive(Debug, Clone)]
enum Row {
    /// A group's header, with how many jobs the group holds.
    Header(JobGroup, usize),
    /// A job.
    Job(JobId, Job),
}

impl Row {
    /// Returns the row's height.
    ///
    /// # Returns
    ///
    /// [`HEADER_HEIGHT`] or [`ROW_HEIGHT`].
    fn height(&self) -> u32 {
        match self {
            Row::Header(..) => HEADER_HEIGHT,
            Row::Job(..) => ROW_HEIGHT,
        }
    }
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A row's button.
    Button(JobId, JobRequest),
    /// A header's Clear button.
    Clear(JobGroup),
    /// The rest of a job's row.
    Row(JobId),
}

/// Formats the time a job still needs, for its status.
///
/// # Arguments
///
/// * `remaining` - The time.
///
/// # Returns
///
/// Such as `12 s left`, `3 min left`, or `2 h 5 min left`.
fn time_left(remaining: Duration) -> String {
    let seconds = remaining.as_secs();

    match seconds {
        0..60 => format!("{seconds} s left"),
        60..3600 => format!("{} min left", seconds / 60),
        _ => format!("{} h {} min left", seconds / 3600, seconds % 3600 / 60),
    }
}

/// Returns the status a row shows on its detail line, at the right.
///
/// # Arguments
///
/// * `job` - The job.
///
/// # Returns
///
/// The speed and time left of a running job, or the name of any other state but failed.
fn status(job: &Job) -> String {
    match job.state {
        JobState::Running => {
            let left = job.remaining.map(time_left).unwrap_or_default();

            match (job.speed.is_empty(), left.is_empty()) {
                (false, false) => format!("{} · {left}", job.speed),
                (false, true) => job.speed.clone(),
                _ => left,
            }
        }
        JobState::Paused => "Paused".to_string(),
        JobState::Waiting => "Waiting".to_string(),
        JobState::Done => "Done".to_string(),
        JobState::Cancelled => "Cancelled".to_string(),
        JobState::Failed => String::new(),
    }
}

/// A list of jobs with live progress.  See the [module documentation](self).
#[derive(Debug)]
pub struct ActivityList {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: only `"scroll"`.
    parts: PartList,
    /// The jobs, shared with the application.
    model: ActivityModel,
    /// The model's revision the rows were copied at, or `None` before the first copy.
    seen: Option<u64>,
    /// The rows shown: each group's header, then its jobs.
    rows: Vec<Row>,
    /// How far the rows are scrolled, in pixels.
    offset: u32,
    /// The selected job.
    selected: Option<JobId>,
    /// The button held down, drawn inverted until released.
    pressed: Option<Target>,
    /// Where the busy bars' blocks are in their trip.
    phase: Duration,
    /// Whether the user moved the scroll bar since it was last read.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
    /// The titles' font.
    title_font: Font,
    /// The detail and status font.
    small_font: Font,
    /// The font of the headers and failure reasons.
    small_bold: Font,
}

impl ActivityList {
    /// Creates a list, 440 by 300 pixels, showing a model's jobs.
    ///
    /// # Arguments
    ///
    /// * `model` - The jobs; keep a clone to update them.
    ///
    /// # Returns
    ///
    /// The new list.
    pub fn new(model: ActivityModel) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::SCROLL
                | EventMask::FOCUS
                | EventMask::TIMER
                | EventMask::CUSTOM
                | EventMask::LIFECYCLE,
        );

        let font = Font::default();
        let mut list = Self {
            core,
            parts: PartList::new(),
            model,
            seen: None,
            rows: Vec::new(),
            offset: 0,
            selected: None,
            pressed: None,
            phase: Duration::ZERO,
            scroll_moved: false,
            wheel: 0.0,
            title_font: font.with_size(13).with_style(FontStyle::BOLD),
            small_font: font.with_size(11),
            small_bold: font.with_size(11).with_style(FontStyle::BOLD),
        };

        list.set_behavior(Behavior::FOCUSABLE);
        list.refresh();
        list
    }

    /// Sets the list's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The list, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the list's size.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The list, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(Size {
            w: width,
            h: height,
        });
        self
    }

    /// Returns the model the list shows; clone it to update the jobs from anywhere.
    ///
    /// # Returns
    ///
    /// The model.
    pub fn model(&self) -> &ActivityModel {
        &self.model
    }

    /// Returns the selected job.
    ///
    /// # Returns
    ///
    /// The job, or `None` when no row is selected.
    pub fn selected(&self) -> Option<JobId> {
        self.selected
    }

    /// Selects a job's row and scrolls it into view, or clears the selection.
    ///
    /// # Arguments
    ///
    /// * `job` - The job, or `None`; a job the list doesn't show selects nothing.
    pub fn select(&mut self, job: Option<JobId>) {
        self.refresh();
        self.selected = job.filter(|&id| self.position_of(id).is_some());

        if let Some(id) = self.selected {
            self.reveal(id);
        }

        self.changed();
    }

    /// Copies the model's jobs into rows if the model changed since the last copy.
    ///
    /// # Returns
    ///
    /// `true` if the rows were copied again.
    fn refresh(&mut self) -> bool {
        if self.seen == Some(self.model.revision()) {
            return false;
        }

        let (revision, jobs) = self.model.snapshot();
        let mut rows = Vec::with_capacity(jobs.len() + JobGroup::ALL.len());

        for group in JobGroup::ALL {
            let start = rows.len();

            rows.push(Row::Header(group, 0));
            rows.extend(
                jobs.iter()
                    .filter(|(_, job)| job.state.group() == group)
                    .map(|(id, job)| Row::Job(*id, job.clone())),
            );

            let count = rows.len() - start - 1;

            if count == 0 {
                rows.truncate(start);
            } else {
                rows[start] = Row::Header(group, count);
            }
        }

        self.rows = rows;
        self.seen = Some(revision);

        if self
            .selected
            .is_some_and(|id| self.position_of(id).is_none())
        {
            self.selected = None;
        }

        if self
            .pressed
            .is_some_and(|target| !self.target_exists(target))
        {
            self.pressed = None;
        }

        self.offset = self.offset.min(self.max_offset());
        self.changed();
        true
    }

    /// Notes that what is shown has changed.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns whether a pressed button or row is still shown.
    ///
    /// # Arguments
    ///
    /// * `target` - The button or row.
    ///
    /// # Returns
    ///
    /// `true` if it is.
    fn target_exists(&self, target: Target) -> bool {
        match target {
            Target::Button(id, request) => self
                .job(id)
                .is_some_and(|job| job.requests().contains(&request)),
            Target::Clear(group) => self
                .rows
                .iter()
                .any(|row| matches!(row, Row::Header(g, _) if *g == group)),
            Target::Row(id) => self.job(id).is_some(),
        }
    }

    /// Returns the copy of a job the list shows.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    ///
    /// # Returns
    ///
    /// The job, or `None` if the list doesn't show it.
    fn job(&self, id: JobId) -> Option<&Job> {
        self.rows.iter().find_map(|row| match row {
            Row::Job(job_id, job) if *job_id == id => Some(job),
            _ => None,
        })
    }

    /// Returns where a job's row is.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    ///
    /// # Returns
    ///
    /// The row's index and its top, in pixels from the first row's; `None` if not shown.
    fn position_of(&self, id: JobId) -> Option<(usize, u32)> {
        let mut top = 0;

        for (index, row) in self.rows.iter().enumerate() {
            if matches!(row, Row::Job(job_id, _) if *job_id == id) {
                return Some((index, top));
            }

            top += row.height();
        }

        None
    }

    /// Returns whether any job is unfinished, so the list keeps looking at the model.
    ///
    /// # Returns
    ///
    /// `true` while a job waits, runs, or is paused.
    fn is_active(&self) -> bool {
        self.rows
            .iter()
            .any(|row| matches!(row, Row::Job(_, job) if !job.state.is_finished()))
    }

    /// Returns whether any running job shows a busy bar.
    ///
    /// # Returns
    ///
    /// `true` if one does.
    fn is_busy(&self) -> bool {
        self.rows.iter().any(
            |row| matches!(row, Row::Job(_, job) if job.state == JobState::Running && job.progress.is_none()),
        )
    }

    /// Returns the height of every row together.
    ///
    /// # Returns
    ///
    /// The height, in pixels.
    fn content_height(&self) -> u32 {
        self.rows.iter().map(Row::height).sum()
    }

    /// Returns the height the rows are shown in.
    ///
    /// # Returns
    ///
    /// The height, in pixels, inside the frame.
    fn view_height(&self) -> u32 {
        self.get_size().h.saturating_sub(2 * FRAME)
    }

    /// Returns the width of a row.
    ///
    /// # Returns
    ///
    /// The width, in pixels, from the frame to the scroll bar.
    fn row_width(&self) -> u32 {
        self.get_size().w.saturating_sub(FRAME + DEFAULT_THICKNESS)
    }

    /// Returns how far the rows can be scrolled.
    ///
    /// # Returns
    ///
    /// The most pixels; `0` when every row fits.
    fn max_offset(&self) -> u32 {
        self.content_height().saturating_sub(self.view_height())
    }

    /// Scrolls by pixels.
    ///
    /// # Arguments
    ///
    /// * `pixels` - How far; positive shows later rows.
    ///
    /// # Returns
    ///
    /// `true` if the rows moved.
    fn scroll_by(&mut self, pixels: i64) -> bool {
        let offset =
            (i64::from(self.offset) + pixels).clamp(0, i64::from(self.max_offset())) as u32;
        let moved = offset != self.offset;

        self.offset = offset;

        if moved {
            self.changed();
        }

        moved
    }

    /// Scrolls so a job's row is in view, the least needed.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    fn reveal(&mut self, id: JobId) {
        let Some((_, top)) = self.position_of(id) else {
            return;
        };
        let view = self.view_height();

        if top < self.offset {
            self.offset = top;
        } else if top + ROW_HEIGHT > self.offset + view {
            self.offset = (top + ROW_HEIGHT).saturating_sub(view);
        }

        self.offset = self.offset.min(self.max_offset());
    }

    /// Returns the rectangles of a job's buttons within its row, left to right.
    ///
    /// # Arguments
    ///
    /// * `job` - The job.
    ///
    /// # Returns
    ///
    /// Each request with its button, relative to the row's top left-hand corner.
    fn buttons(&self, job: &Job) -> Vec<(JobRequest, Rect)> {
        let requests = job.requests();
        let mut x = self.buttons_left(requests.len());
        let y = ((ROW_HEIGHT - BUTTON_HEIGHT) / 2) as i32;

        requests
            .into_iter()
            .map(|request| {
                let rect = Rect::new(x, y, BUTTON_WIDTH, BUTTON_HEIGHT);

                x += (BUTTON_WIDTH + BUTTON_GAP) as i32;
                (request, rect)
            })
            .collect()
    }

    /// Returns where the first of a row's buttons starts.
    ///
    /// # Arguments
    ///
    /// * `count` - How many buttons the row has.
    ///
    /// # Returns
    ///
    /// The left edge, relative to the row; the row's right padding when it has none.
    fn buttons_left(&self, count: usize) -> i32 {
        let count = count as u32;
        let width = count * BUTTON_WIDTH + count.saturating_sub(1) * BUTTON_GAP;

        self.row_width().saturating_sub(PAD + width) as i32
    }

    /// Returns the rectangle of a header's Clear button.
    ///
    /// # Returns
    ///
    /// The button, relative to the header's top left-hand corner.
    fn clear_rect(&self) -> Rect {
        let x = self.row_width().saturating_sub(PAD + CLEAR_WIDTH) as i32;

        Rect::new(
            x,
            ((HEADER_HEIGHT - CLEAR_HEIGHT) / 2) as i32,
            CLEAR_WIDTH,
            CLEAR_HEIGHT,
        )
    }

    /// Finds what is at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the list.
    ///
    /// # Returns
    ///
    /// The button, Clear button, or row there, or `None`.
    fn target_at(&self, at: Point) -> Option<Target> {
        let x = at.x - FRAME as i32;
        let y = at.y - FRAME as i32;

        if x < 0 || x >= self.row_width() as i32 || y < 0 || y >= self.view_height() as i32 {
            return None;
        }

        let mut top = -(self.offset as i32);

        for row in &self.rows {
            let height = row.height() as i32;

            if y < top + height {
                let inside = point(x, y - top);

                return match row {
                    Row::Header(group, _) => (group.is_clearable()
                        && self.clear_rect().contains(inside.x, inside.y))
                    .then_some(Target::Clear(*group)),
                    Row::Job(id, job) => Some(
                        self.buttons(job)
                            .into_iter()
                            .find(|(_, rect)| rect.contains(inside.x, inside.y))
                            .map_or(Target::Row(*id), |(request, _)| {
                                Target::Button(*id, request)
                            }),
                    ),
                };
            }

            top += height;
        }

        None
    }

    /// Asks the application for something of a job, if its row offers it: leaves the request in
    /// the model and posts [`JobRequested`].
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `request` - What to ask.
    /// * `ctx` - Posts the event.
    fn ask(&mut self, id: JobId, request: JobRequest, ctx: &mut EventCtx) {
        if !self
            .job(id)
            .is_some_and(|job| job.requests().contains(&request))
        {
            return;
        }

        self.model.request(id, request);
        ctx.post(
            EventTarget::ApplicationOnly,
            JobRequested {
                id: self.get_id(),
                job: id,
                request,
            },
        );
    }

    /// Does what a released button does.
    ///
    /// # Arguments
    ///
    /// * `target` - The button.
    /// * `ctx` - Posts the events.
    fn activate(&mut self, target: Target, ctx: &mut EventCtx) {
        match target {
            Target::Button(id, request) => self.ask(id, request, ctx),
            Target::Clear(group) => {
                let jobs = self.model.clear(group);

                self.refresh();

                if !jobs.is_empty() {
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        RowsCleared {
                            id: self.get_id(),
                            group,
                            jobs,
                        },
                    );
                }
            }
            Target::Row(_) => {}
        }
    }

    /// Handles a left button press: selects the row, and holds a button down.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the list.
    fn press(&mut self, at: Point) {
        let target = self.target_at(at);

        if let Some(Target::Button(id, _) | Target::Row(id)) = target {
            self.selected = Some(id);
        }

        self.pressed = target.filter(|t| !matches!(t, Target::Row(_)));
        self.changed();
    }

    /// Handles a left button release: a button released where it was pressed does its work.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the list.
    /// * `ctx` - Posts the events.
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        let Some(pressed) = self.pressed.take() else {
            return;
        };

        self.changed();

        if self.target_at(at) == Some(pressed) {
            self.activate(pressed, ctx);
        }
    }

    /// Handles a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Posts the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the list used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI | Modifiers::ALT) {
            return Propagation::Continue;
        }

        let jobs: Vec<JobId> = self
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Job(id, _) => Some(*id),
                Row::Header(..) => None,
            })
            .collect();
        let Some(last) = jobs.len().checked_sub(1) else {
            return Propagation::Continue;
        };
        let current = self
            .selected
            .and_then(|id| jobs.iter().position(|&job| job == id));
        let page = (self.view_height() / ROW_HEIGHT).max(1) as usize;

        let target = match key {
            Key::Up => current.map_or(last, |n| n.saturating_sub(1)),
            Key::Down => current.map_or(0, |n| (n + 1).min(last)),
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => current.map_or(0, |n| n.saturating_sub(page)),
            Key::PageDown => current.map_or(0, |n| (n + page).min(last)),
            Key::Char(' ') | Key::Delete | Key::Return | Key::KpEnter => {
                let Some(id) = self.selected else {
                    return Propagation::Continue;
                };
                let request = match (key, self.job(id).map(|job| job.state)) {
                    (Key::Char(' '), Some(JobState::Paused)) => JobRequest::Resume,
                    (Key::Char(' '), _) => JobRequest::Pause,
                    (Key::Delete, _) => JobRequest::Cancel,
                    _ => JobRequest::Retry,
                };

                self.ask(id, request, ctx);
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };

        self.selected = Some(jobs[target]);
        self.reveal(jobs[target]);
        self.changed();
        Propagation::Stop
    }

    /// Draws a progress bar: a frame, and a fill or, for an unknown amount, the moving block.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `bar` - Where.
    /// * `progress` - The fraction done, or `None` for busy.
    /// * `colors` - The row's fill and ink.
    fn paint_bar(
        &self,
        p: &mut dyn Painter,
        bar: Rect,
        progress: Option<f64>,
        colors: (Color, Color),
    ) {
        let (paper, ink) = colors;

        p.fill_rect(bar, paper);
        paint::border_rect(p, bar, ink, 1);

        let inner = Rect::new(
            bar.x + 2,
            bar.y + 2,
            bar.w.saturating_sub(4),
            bar.h.saturating_sub(4),
        );

        if inner.w == 0 || inner.h == 0 {
            return;
        }

        match progress {
            Some(fraction) => {
                let width = (f64::from(inner.w) * fraction).round() as u32;

                if width > 0 {
                    p.fill_rect(Rect::new(inner.x, inner.y, width, inner.h), ink);
                }
            }
            None => {
                let t = self.phase.as_secs_f64() / SWEEP.as_secs_f64();
                let at = if t <= 1.0 { t } else { 2.0 - t };
                let block = BUSY_BLOCK.min(inner.w);
                let x = inner.x + (f64::from(inner.w - block) * at).round() as i32;

                p.fill_rect(Rect::new(x, inner.y, block, inner.h), ink);
            }
        }
    }

    /// Draws a group's header: a gray band, the title and count in bold, and Clear on finished
    /// groups.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `top` - The header's top edge, in the list's coordinates.
    /// * `group` - The group.
    /// * `count` - How many jobs it holds.
    fn paint_header(&self, p: &mut dyn Painter, top: i32, group: JobGroup, count: usize) {
        let x = FRAME as i32;
        let width = self.row_width();
        let style = TextStyle::new(self.small_bold.clone(), INK, TextJustify::Left);
        let small = TextStyle::new(self.small_font.clone(), INK, TextJustify::Center);

        p.fill_rect(Rect::new(x, top, width, HEADER_HEIGHT), HEADER_FILL);
        p.fill_rect(Rect::new(x, top + HEADER_HEIGHT as i32 - 1, width, 1), INK);
        paint::text(
            p,
            Rect::new(
                x + PAD as i32,
                top,
                width.saturating_sub(2 * PAD),
                HEADER_HEIGHT - 1,
            ),
            &style,
            INK,
            &format!("{} ({count})", group.title()),
            Truncate::End,
        );

        if group.is_clearable() {
            let rect = self.clear_rect();
            let button = Rect::new(x + rect.x, top + rect.y, rect.w, rect.h);
            let (fill, color) = paint::pressed_colors(
                self.pressed == Some(Target::Clear(group)),
                Color::WHITE,
                INK,
            );

            p.fill_rect(button, fill);
            paint::border_rect(p, button, INK, 1);
            paint::text(p, button, &small, color, "Clear", Truncate::End);
        }
    }

    /// Draws a job's row: icon, title, detail and status, the progress bar or the failure
    /// reason, and its buttons.  A selected row is inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `top` - The row's top edge, in the list's coordinates.
    /// * `id` - The job.
    /// * `job` - The job's copy.
    fn paint_job(&self, p: &mut dyn Painter, top: i32, id: JobId, job: &Job) {
        let x = FRAME as i32;
        let width = self.row_width();
        let selected = self.selected == Some(id);
        let (paper, ink) = paint::pressed_colors(selected, Color::WHITE, INK);
        let soft = if selected { SOFT_INVERTED } else { SOFT };
        let buttons = self.buttons(job);
        let text_x = x + TEXT_X as i32;
        let text_right = if buttons.is_empty() {
            x + width.saturating_sub(PAD) as i32
        } else {
            x + self.buttons_left(buttons.len()) - TEXT_GAP as i32
        };
        let text_width = (text_right - text_x).max(0) as u32;
        let title = TextStyle::new(self.title_font.clone(), ink, TextJustify::Left);
        let small = TextStyle::new(self.small_font.clone(), soft, TextJustify::Left);
        let small_right = TextStyle::new(self.small_font.clone(), soft, TextJustify::Right);
        let bold = TextStyle::new(self.small_bold.clone(), ink, TextJustify::Left);
        let label = TextStyle::new(self.small_font.clone(), INK, TextJustify::Center);

        p.fill_rect(Rect::new(x, top, width, ROW_HEIGHT), paper);
        p.fill_rect(Rect::new(x, top + ROW_HEIGHT as i32 - 1, width, 1), RULE);

        if let Some(icon) = &job.icon {
            let square = Rect::new(x + PAD as i32, top + 6, ICON_SIDE, ICON_SIDE);

            // A missing image draws nothing: the row still shows its title.
            let _ = image_list::draw(p, icon, square, ink, selected);
        }

        paint::text(
            p,
            Rect::new(text_x, top + 2, text_width, 18),
            &title,
            ink,
            &job.title,
            Truncate::End,
        );

        let status = status(job);
        let status_width = if status.is_empty() {
            0
        } else {
            p.text_width(&small, &status) + PAD
        };

        paint::text(
            p,
            Rect::new(
                text_x,
                top + 20,
                text_width.saturating_sub(status_width),
                16,
            ),
            &small,
            soft,
            &job.detail,
            Truncate::End,
        );

        if !status.is_empty() {
            paint::text(
                p,
                Rect::new(text_x, top + 20, text_width, 16),
                &small_right,
                soft,
                &status,
                Truncate::Start,
            );
        }

        match job.state {
            JobState::Failed => {
                p.fill_rect(Rect::new(text_x + 1, top + 38, 8, 8), ink);
                paint::text(
                    p,
                    Rect::new(text_x + 14, top + 34, text_width.saturating_sub(14), 16),
                    &bold,
                    ink,
                    &format!("Failed: {}", job.reason),
                    Truncate::End,
                );
            }
            JobState::Running | JobState::Paused | JobState::Waiting => {
                let bar = Rect::new(text_x, top + 37, text_width, BAR_HEIGHT);
                let progress = if job.state == JobState::Running {
                    job.progress
                } else {
                    job.progress.or(Some(0.0))
                };

                self.paint_bar(p, bar, progress, (paper, ink));
            }
            JobState::Done | JobState::Cancelled => {}
        }

        for (request, rect) in buttons {
            let button = Rect::new(x + rect.x, top + rect.y, rect.w, rect.h);
            let pressed = self.pressed == Some(Target::Button(id, request));
            let (fill, color) = paint::pressed_colors(pressed, Color::WHITE, INK);
            let frame = if selected && !pressed {
                Color::WHITE
            } else {
                INK
            };

            p.fill_rect(button, fill);
            paint::border_rect(p, button, frame, 1);
            paint::text(p, button, &label, color, request.label(), Truncate::End);
        }
    }

    /// Returns the selected row's rectangle, if it is in view.
    ///
    /// # Returns
    ///
    /// The row, in the list's coordinates.
    fn selected_rect(&self) -> Option<Rect> {
        let (_, top) = self.position_of(self.selected?)?;
        let y = FRAME as i32 + top as i32 - self.offset as i32;
        let bottom = FRAME as i32 + self.view_height() as i32;

        (y >= FRAME as i32 && y + ROW_HEIGHT as i32 <= bottom)
            .then(|| Rect::new(FRAME as i32, y, self.row_width(), ROW_HEIGHT))
    }
}

impl Widget for ActivityList {
    /// Returns the list's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the list's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the list to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Activity", whose value is the selected job: its title, state, and status
    /// or failure reason.
    fn accessibility(&self) -> AccessInfo {
        let value = self
            .selected
            .and_then(|id| self.job(id))
            .map(|job| {
                let state = match job.state {
                    JobState::Failed => format!("Failed: {}", job.reason),
                    _ => status(job),
                };

                format!("{}: {state}", job.title)
            })
            .unwrap_or_default();

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Activity")
            .with_value(value)
    }

    /// Draws the rows in view flat: white, with a one-pixel frame, gray group headers, a rule
    /// between rows, and the selected row inverted.  Only the rows in view are drawn.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the list.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();

        paint::fill(p, appearance.background.unwrap_or(Color::WHITE));

        let view = Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.row_width(),
            self.view_height(),
        );
        let bottom = view.y + view.h as i32;
        let mut top = view.y - self.offset as i32;

        p.clip(Some(view));

        for row in &self.rows {
            let height = row.height() as i32;

            if top >= bottom {
                break;
            }

            if top + height > view.y {
                match row {
                    Row::Header(group, count) => self.paint_header(p, top, *group, *count),
                    Row::Job(id, job) => self.paint_job(p, top, *id, job),
                }
            }

            top += height;
        }

        p.clip(None);
        paint::border(p, self.get_size(), INK, FRAME as u8);
    }

    /// Puts the focus outline around the selected row while it is in view.
    ///
    /// # Returns
    ///
    /// The selected row inset by two pixels, or the list's bounds inset as usual.
    fn focus_rect(&self) -> Option<Rect> {
        match self.selected_rect() {
            Some(row) => Some(Rect::new(
                row.x + 2,
                row.y + 2,
                row.w.saturating_sub(4),
                row.h.saturating_sub(5),
            )),
            None => paint::inset_rect(self.get_size(), paint::FOCUS_INSET),
        }
    }

    /// Draws the focus outline white on the inverted selected row.
    ///
    /// # Returns
    ///
    /// `true` while the selected row is in view.
    fn focus_on_dark(&self) -> bool {
        self.selected_rect().is_some()
    }

    /// Looks at the model first, then handles the animation tick, clicks on the buttons and rows,
    /// the wheel, and, while focused, the keyboard.  While a job is unfinished it asks for the
    /// next tick.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts [`JobRequested`] and [`RowsCleared`], and asks for animation ticks.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the list used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        self.refresh();

        let propagation = match event {
            Event::Tick { elapsed } => {
                self.phase = Duration::from_nanos(
                    ((self.phase + *elapsed).as_nanos() % (SWEEP * 2).as_nanos()) as u64,
                );

                if self.is_busy() {
                    self.set_invalidated(true);
                }

                Propagation::Continue
            }
            Event::Custom(custom)
                if custom
                    .payload::<ModelChanged>()
                    .is_some_and(|changed| changed.0 == self.model.key()) =>
            {
                Propagation::Continue
            }
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                let origin = ctx.origin();

                self.press(point(position.x - origin.x, position.y - origin.y));
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.pressed.is_some() => {
                let origin = ctx.origin();

                self.release(point(position.x - origin.x, position.y - origin.y), ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                self.wheel += -precise.y * WHEEL_STEP;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i64) {
                    self.scroll_moved = false;
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        };

        if self.is_active() {
            ctx.request_animation();
        }

        propagation
    }

    /// Returns the list as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the list as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ActivityList {
    /// Creates the scroll bar part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("scroll", ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"scroll"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the scroll bar along the right edge, as tall as the list so its border shares the
    /// frame's top, right, and bottom edges.
    ///
    /// # Returns
    ///
    /// The scroll bar and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();

        self.parts
            .get("scroll")
            .map(|id| {
                let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

                (id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h))
            })
            .into_iter()
            .collect()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.name_of(part) == Some("scroll")
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Follows the scroll bar if the user moved it, then sets the scroll bar's thumb to what is
    /// in view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let max = self.max_offset();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.offset = ((bar.get_value() * f64::from(max)).round() as u32).min(max);
            self.set_invalidated(true);
        }

        let total = f64::from(self.content_height().max(1));
        let view = f64::from(self.view_height());

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(view, total);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(f64::from(ROW_HEIGHT) / f64::from(max));

                if (bar.get_value() * f64::from(max)).round() as u32 != self.offset {
                    bar.set_value(f64::from(self.offset) / f64::from(max));
                }
            }
        }
    }
}

/// Callbacks for activity list events, registered by list ID.
pub trait ActivityListCallbacks<S> {
    /// Registers a callback that runs each time a row's button, or its key, asks something of a
    /// job.
    ///
    /// # Arguments
    ///
    /// * `id` - The list.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the list's ID, the
    ///   job, and the request.
    fn on_job_request<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, JobId, JobRequest) + 'static;
}

impl<S: 'static> ActivityListCallbacks<S> for Engine<S> {
    /// See [`ActivityListCallbacks::on_job_request`].
    ///
    /// # Arguments
    ///
    /// * `id` - The list.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the list's ID, the
    ///   job, and the request.
    fn on_job_request<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, JobId, JobRequest) + 'static,
    {
        self.on_custom::<JobRequested, _>(move |state, ui, _source, requested| {
            if requested.id == id {
                callback(state, ui, id, requested.job, requested.request);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list 440 pixels wide showing `rows` job rows, over a model with the jobs given.
    fn list(jobs: &[Job], rows: u32) -> (ActivityList, Vec<JobId>) {
        let model = ActivityModel::new();
        let ids = jobs.iter().map(|job| model.add(job.clone())).collect();
        let list = ActivityList::new(model).size(440, rows * ROW_HEIGHT + HEADER_HEIGHT + 2);

        (list, ids)
    }

    #[test]
    fn time_left_reads_in_seconds_minutes_and_hours() {
        assert_eq!(time_left(Duration::from_secs(12)), "12 s left");
        assert_eq!(time_left(Duration::from_secs(150)), "2 min left");
        assert_eq!(time_left(Duration::from_secs(7500)), "2 h 5 min left");
    }

    #[test]
    fn the_status_names_the_speed_and_time_of_a_running_job_or_its_state() {
        let mut job = Job::new("a").state(JobState::Running);

        assert_eq!(status(&job), "");

        job.speed = "4.2 MB/s".into();
        assert_eq!(status(&job), "4.2 MB/s");

        job.remaining = Some(Duration::from_secs(120));
        assert_eq!(status(&job), "4.2 MB/s · 2 min left");

        job.speed.clear();
        assert_eq!(status(&job), "2 min left");
        assert_eq!(status(&job.clone().state(JobState::Paused)), "Paused");
        assert_eq!(status(&job.state(JobState::Failed)), "");
    }

    #[test]
    fn rows_are_grouped_by_state_and_empty_groups_are_left_out() {
        let (list, ids) = list(
            &[
                Job::new("failed").state(JobState::Failed),
                Job::new("running").state(JobState::Running),
                Job::new("paused").state(JobState::Paused),
                Job::new("done").state(JobState::Done),
            ],
            4,
        );
        let shape: Vec<String> = list
            .rows
            .iter()
            .map(|row| match row {
                Row::Header(group, count) => format!("{}({count})", group.title()),
                Row::Job(_, job) => job.title.clone(),
            })
            .collect();

        assert_eq!(
            shape,
            [
                "Running(2)",
                "running",
                "paused",
                "Done(1)",
                "done",
                "Failed(1)",
                "failed"
            ]
        );
        assert_eq!(list.position_of(ids[1]), Some((1, HEADER_HEIGHT)));
    }

    #[test]
    fn the_rows_are_copied_again_only_when_the_model_changed() {
        let (mut list, ids) = list(&[Job::new("a")], 2);

        assert!(!list.refresh());

        list.model().set_state(ids[0], JobState::Running);
        assert!(list.refresh());
        assert!(!list.refresh());
        assert!(list.is_active());

        list.model().set_state(ids[0], JobState::Done);
        list.refresh();
        assert!(!list.is_active());
    }

    #[test]
    fn buttons_and_clear_are_found_where_they_are_drawn() {
        let (list, ids) = list(
            &[
                Job::new("running").state(JobState::Running),
                Job::new("done").state(JobState::Done),
            ],
            4,
        );
        let width = list.row_width() as i32;
        let row_y = (FRAME + HEADER_HEIGHT + ROW_HEIGHT / 2) as i32;
        let cancel_x = FRAME as i32 + width - PAD as i32 - BUTTON_WIDTH as i32 / 2;
        let pause_x = cancel_x - (BUTTON_WIDTH + BUTTON_GAP) as i32;
        let done_header_y = (FRAME + HEADER_HEIGHT + ROW_HEIGHT + HEADER_HEIGHT / 2) as i32;

        assert_eq!(
            list.target_at(point(cancel_x, row_y)),
            Some(Target::Button(ids[0], JobRequest::Cancel))
        );
        assert_eq!(
            list.target_at(point(pause_x, row_y)),
            Some(Target::Button(ids[0], JobRequest::Pause))
        );
        assert_eq!(list.target_at(point(60, row_y)), Some(Target::Row(ids[0])));
        assert_eq!(
            list.target_at(point(cancel_x, done_header_y)),
            Some(Target::Clear(JobGroup::Done))
        );
        assert_eq!(list.target_at(point(60, 5)), None);
        assert_eq!(list.target_at(point(width + 5, row_y)), None);
    }

    #[test]
    fn scrolling_stops_at_the_last_row_and_selection_reveals_its_row() {
        let jobs: Vec<Job> = (0..10).map(|n| Job::new(format!("job {n}"))).collect();
        let (mut list, ids) = list(&jobs, 3);
        let max = HEADER_HEIGHT + 10 * ROW_HEIGHT - list.view_height();

        assert!(list.scroll_by(10_000));
        assert_eq!(list.offset, max);
        assert!(!list.scroll_by(1));

        list.select(Some(ids[0]));
        assert_eq!(list.offset, HEADER_HEIGHT);
        assert_eq!(list.selected(), Some(ids[0]));
    }

    #[test]
    fn a_removed_job_loses_its_selection() {
        let (mut list, ids) = list(&[Job::new("a"), Job::new("b")], 2);

        list.select(Some(ids[1]));
        list.model().remove(ids[1]);
        list.refresh();

        assert_eq!(list.selected(), None);
    }
}
