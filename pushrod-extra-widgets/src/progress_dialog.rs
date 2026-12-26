// Progress Dialog Widget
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

//! # Progress dialog
//!
//! A modal dialog with a message, a progress bar, and Cancel, for long tasks such as an export.
//!
//! ```text
//!  +------------------- Exporting -------------------+
//!  |  Writing page 12 of 40...                       |
//!  |  [###########                                 ] |
//!  |  About 1 minute left                            |
//!  |                                       [Cancel]  |
//!  +-------------------------------------------------+
//! ```
//!
//! [`ProgressDialog::start`] returns a [`ProgressHandle`].  The task reports how far it is with
//! [`ProgressHandle::set_progress`] and [`ProgressHandle::set_message`], usually from a timer or
//! an idle callback, and calls [`ProgressHandle::finish`] when it ends.
//!
//! - **Delay.**  The dialog appears only once the task has run for half a second
//!   ([`ProgressHandle::set_delay`]), so a quick task never flashes it.  Until then the window
//!   takes input as usual.
//! - **Cancel.**  Pressing Cancel (or Escape) does not close the dialog or stop anything by
//!   itself.  It makes [`ProgressHandle::cancelled`] return `true`, shows "Cancelling…", disables
//!   the button, and posts [`CancelRequested`].  The task stops when it sees this, and calls
//!   [`ProgressHandle::finish`].
//! - **Always finish.**  A dialog whose task never calls [`ProgressHandle::finish`] stays open.
//!
//! The dialog counts time from the frames the engine draws, so a task that blocks the event loop
//! shows nothing: do the work in slices, or on another thread that reports back with
//! [`Engine::sender`](pushrod::engine::Engine::sender).
//!
//! A window's finished progress dialog stays in it, hidden, and the next task uses it again.  A
//! task started right after [`ProgressHandle::finish`], in the same callback, keeps the dialog on
//! screen.
//!
//! The parts are ordinary widgets named `"title"`, `"message"`, `"bar"`, `"time"`, and
//! `"cancel"`; get one with `cache.part(dialog, "bar")` to restyle it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::geometry::{Rect, point, size};
use pushrod::locale::Locale;
use pushrod::paint::{self, Painter};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;

/// The dialog's background color.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The color of the estimated time remaining.
const TIME_COLOR: Color = Color::RGB(90, 90, 90);

/// The dialog's width and height, in pixels.
const WIDTH: u32 = 360;
const HEIGHT: u32 = 140;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The space between the dialog's left edge and its contents, in pixels.
const MARGIN: i32 = 16;

/// The width of the message, the bar, and the time, in pixels.
const CONTENT_WIDTH: u32 = 326;

/// How long a task runs before its dialog appears, unless the handle says otherwise.
const DELAY: Duration = Duration::from_millis(500);

/// How often the estimated time remaining is worked out again.
const ESTIMATE_EVERY: Duration = Duration::from_secs(1);

/// What the dialog shows once Cancel is pressed.
const CANCELLING: &str = "Cancelling\u{2026}";

/// The events a progress dialog reports to form files and designers.
pub(crate) const PROGRESS_DIALOG_EVENTS: &[EventInfo] = &[EventInfo::new(
    "CancelRequested",
    "Cancel was pressed; the task should stop.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_cancel")];

/// Payload of the custom event posted when Cancel is pressed.  Receive it with
/// [`ProgressDialogCallbacks::on_cancel`], or ask [`ProgressHandle::cancelled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelRequested {
    /// The progress dialog.
    pub id: WidgetId,
}

/// What a task has told its dialog, shared by the handle and the dialog.
#[derive(Debug)]
struct Task {
    title: String,
    message: String,
    /// How far the task is, from 0 to 1, or `None` if it can't tell.
    fraction: Option<f64>,
    delay: Duration,
    time_left: bool,
    cancelled: bool,
    finished: bool,
    /// Whether something changed that the dialog does not show yet.
    changed: bool,
}

impl Task {
    /// Returns a task that has just started.
    fn new(title: String, message: String) -> Self {
        Self {
            title,
            message,
            fraction: None,
            delay: DELAY,
            time_left: false,
            cancelled: false,
            finished: false,
            changed: true,
        }
    }
}

/// A task's side of its progress dialog, returned by [`ProgressDialog::start`].  Clones refer to
/// the same task, so one can go into each callback that needs it.
///
/// It belongs to the thread that runs the window.
#[derive(Debug, Clone)]
pub struct ProgressHandle {
    id: WidgetId,
    task: Rc<RefCell<Task>>,
}

impl ProgressHandle {
    /// Returns the dialog showing the task, for [`ProgressDialogCallbacks::on_cancel`] or to
    /// reach its parts.  A later task may use the same dialog.
    ///
    /// # Returns
    ///
    /// The dialog's `Widget` ID.
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// Says how far the task is.  A new task starts out not knowing.
    ///
    /// # Arguments
    ///
    /// * `fraction` - From `0.0` (nothing done) to `1.0` (all done), or `None` to show a busy bar
    ///   while the length of the work is unknown.
    pub fn set_progress(&self, fraction: Option<f64>) {
        let mut task = self.task.borrow_mut();

        if task.fraction != fraction {
            task.fraction = fraction;
            task.changed = true;
        }
    }

    /// Changes the line above the bar.  After Cancel is pressed the dialog keeps showing
    /// "Cancelling…" instead.
    ///
    /// # Arguments
    ///
    /// * `message` - What the task is doing, such as `"Writing page 12 of 40"`.
    pub fn set_message(&self, message: impl Into<String>) {
        let message = message.into();
        let mut task = self.task.borrow_mut();

        if task.message != message {
            task.message = message;
            task.changed = true;
        }
    }

    /// Sets how long the task runs before the dialog appears, half a second unless set.  It has
    /// no effect once the dialog is showing.
    ///
    /// # Arguments
    ///
    /// * `delay` - The time from [`ProgressDialog::start`]; zero shows the dialog on the next
    ///   frame.
    pub fn set_delay(&self, delay: Duration) {
        self.task.borrow_mut().delay = delay;
    }

    /// Shows or hides an estimate of the time remaining, such as "About 1 minute left".  It is
    /// hidden unless asked for.  The estimate assumes the work goes on at the rate so far, and
    /// appears once there is some progress to judge by.
    ///
    /// # Arguments
    ///
    /// * `shown` - `true` to show it.
    pub fn set_time_left(&self, shown: bool) {
        let mut task = self.task.borrow_mut();

        if task.time_left != shown {
            task.time_left = shown;
            task.changed = true;
        }
    }

    /// Returns whether Cancel was pressed.  The task checks it between steps, and stops.
    ///
    /// # Returns
    ///
    /// `true` once Cancel has been pressed.
    pub fn cancelled(&self) -> bool {
        self.task.borrow().cancelled
    }

    /// Ends the task: the dialog closes on the next frame, or never appears if it hasn't yet.
    /// While another modal dialog is open above it, it closes once that one has.  Calls on the
    /// handle after this change nothing on screen.
    pub fn finish(&self) {
        let mut task = self.task.borrow_mut();

        task.finished = true;
        task.changed = true;
    }
}

/// The progress dialog.  Start one with [`ProgressDialog::start`].  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use std::time::Duration;
///
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::progress_dialog::ProgressDialog;
///
/// let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
///
/// engine.on_start(|_, ui| {
///     let progress = ProgressDialog::start(ui, "Exporting", "Writing page 1 of 40");
///
///     progress.set_progress(Some(0.0));
///     // A timer or idle callback keeps a clone of the handle, does a page at a time, and
///     // calls `finish` after the last one, or once `cancelled` returns true.
///     progress.finish();
/// });
/// ```
#[derive(Debug)]
pub struct ProgressDialog {
    core: WidgetCore,
    parts: PartList,
    /// The task being shown, or `None` for a dialog that has not been used.
    task: Option<Rc<RefCell<Task>>>,
    /// Whether the dialog has appeared and not yet closed.
    open: bool,
    /// How long the task has run, counted from the frames since its first.
    elapsed: Duration,
    ticked: bool,
    /// The estimated time remaining as last worked out, and when.
    estimate: String,
    estimated_at: Option<Duration>,
    /// The caption the dialog last gave Cancel, which follows the locale.
    caption: String,
}

impl Default for ProgressDialog {
    /// Returns [`ProgressDialog::new`].
    ///
    /// # Returns
    ///
    /// The new dialog.
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressDialog {
    /// Creates a dialog with no task, which stays hidden until [`ProgressDialog::start`] uses
    /// it.  `start` adds one itself when it needs to; add one at setup only to know its ID in
    /// advance, for [`ProgressDialogCallbacks::on_cancel`].
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        core.set_event_mask(EventMask::TIMER);

        let mut dialog = Self {
            core,
            parts: PartList::new(),
            task: None,
            open: false,
            elapsed: Duration::ZERO,
            ticked: false,
            estimate: String::new(),
            estimated_at: None,
            caption: strings::text(strings::CANCEL),
        };

        dialog.set_color(PANEL_COLOR);
        // It closes the way every dialog does, by being dismissed; here it dismisses itself.
        dialog.set_behavior(Behavior::DISMISSES_DIALOG | Behavior::HIDDEN);
        dialog
    }

    /// Starts showing a task.  The dialog appears, centered and modal, if the task is still
    /// running after the delay.
    ///
    /// A dialog still on top for a task that has just finished, such as the phase before this
    /// one, stays there and shows the new task at once.  Otherwise the window's first idle
    /// progress dialog is used; one is added if there is none.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `title` - The text of the title bar, such as `"Exporting"`.
    /// * `message` - The line above the bar to start with.
    ///
    /// # Returns
    ///
    /// The handle the task reports through.  The bar starts busy.
    pub fn start<S>(
        ui: &mut Ui<S>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> ProgressHandle {
        let cache = ui.widgets();
        let dialog_at = |id| cache.get_as::<ProgressDialog>(id);
        // One that `finish` has not closed yet comes first, so a task's next phase stays in it.
        let showing = cache
            .top_modal()
            .filter(|&id| dialog_at(id).is_some_and(|d| d.open && d.is_finished()));
        let idle = showing.or_else(|| {
            cache
                .children_of(ROOT_WIDGET_ID)
                .iter()
                .copied()
                .find(|&id| dialog_at(id).is_some_and(|d| !d.open && d.is_finished()))
        });
        let id = idle.unwrap_or_else(|| cache.add_child(ROOT_WIDGET_ID, Box::new(Self::new())));
        let task = Rc::new(RefCell::new(Task::new(title.into(), message.into())));

        if let Some(dialog) = cache.get_as_mut::<ProgressDialog>(id) {
            dialog.begin(task.clone());
        }

        cache.request_animation(id);
        ProgressHandle { id, task }
    }

    /// Returns whether the dialog has no task still running.
    fn is_finished(&self) -> bool {
        self.task.as_ref().is_none_or(|task| task.borrow().finished)
    }

    /// Takes up a new task: unseen until the delay has passed, or at once if the dialog is
    /// still on screen.
    fn begin(&mut self, task: Rc<RefCell<Task>>) {
        self.task = Some(task);
        self.elapsed = Duration::ZERO;
        self.ticked = false;
        self.estimate.clear();
        self.estimated_at = None;
        if !self.open {
            self.set_size(size(0, 0));
        }

        // A form's behavior flags replace the ones `new` set.
        self.set_behavior((self.behavior() | Behavior::DISMISSES_DIALOG) - Behavior::HIDDEN);
    }

    /// Works out the estimated time remaining again, if it is time to.
    ///
    /// # Returns
    ///
    /// Whether the text changed.
    fn update_estimate(&mut self) -> bool {
        let Some(task) = &self.task else {
            return false;
        };
        let task = task.borrow();
        let fraction = task
            .fraction
            .filter(|&f| task.time_left && !task.cancelled && f > 0.0 && f < 1.0);
        let estimate = match fraction {
            Some(fraction) if self.elapsed >= ESTIMATE_EVERY => {
                if self
                    .estimated_at
                    .is_some_and(|at| self.elapsed.saturating_sub(at) < ESTIMATE_EVERY)
                {
                    return false;
                }

                self.estimated_at = Some(self.elapsed);
                time_left(self.elapsed.as_secs_f64() * (1.0 - fraction) / fraction)
            }
            _ => {
                self.estimated_at = None;
                String::new()
            }
        };
        let changed = estimate != self.estimate;

        self.estimate = estimate;
        changed
    }

    /// Brings the parts up to date with the task.
    fn show_task(&mut self, cache: &mut WidgetCache) {
        let Some(task) = &self.task else {
            return;
        };
        let mut task = task.borrow_mut();

        task.changed = false;

        let message = if task.cancelled {
            CANCELLING
        } else {
            &task.message
        };

        if let Some(title) = self
            .parts
            .get("title")
            .and_then(|id| cache.get_as_mut::<BoxedLabel>(id))
            && title.get_text() != task.title
        {
            title.set_text(task.title.clone());
        }

        for (name, text) in [("message", message), ("time", self.estimate.as_str())] {
            if let Some(part) = self
                .parts
                .get(name)
                .and_then(|id| cache.get_as_mut::<Text>(id))
                && part.get_text() != text
            {
                part.set_text(text.to_string());
            }
        }

        if let Some(id) = self.parts.get("bar")
            && let Some(bar) = cache.get_as_mut::<ProgressBar>(id)
        {
            let value = task.fraction;

            // Setting the same value again would start the busy block over.
            if bar.get_value() != value {
                bar.set_value(value);
            }

            if value.is_none() {
                cache.request_animation(id);
            }
        }

        if let Some(cancel) = self.parts.get("cancel").and_then(|id| cache.get_mut(id))
            && cancel.is_enabled() == task.cancelled
        {
            cancel.set_enabled(!task.cancelled);
            cancel.set_invalidated(true);
        }
    }

    /// Shows or hides every part.
    fn set_parts_hidden(&self, cache: &mut WidgetCache, hidden: bool) {
        for name in ["title", "message", "bar", "time", "cancel"] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id)) {
                part.set_hidden(hidden);
                part.set_invalidated(true);
            }
        }
    }

    /// Puts the dialog in the middle of the window.
    fn center(&mut self, cache: &WidgetCache) {
        if let Some(root) = cache.get(ROOT_WIDGET_ID) {
            let window = root.get_size();
            let origin = point(
                (window.w.saturating_sub(WIDTH) / 2) as i32,
                (window.h.saturating_sub(HEIGHT) / 2) as i32,
            );

            if self.get_origin() != origin {
                self.set_origin(origin);
            }
        }
    }
}

/// Words an estimate of the time remaining.
///
/// # Arguments
///
/// * `seconds` - The estimate.
///
/// # Returns
///
/// The line to show.
fn time_left(seconds: f64) -> String {
    let seconds = seconds.ceil().max(1.0);
    let (count, unit) = if seconds < 60.0 {
        (seconds, "second")
    } else if seconds < 3570.0 {
        ((seconds / 60.0).round(), "minute")
    } else {
        ((seconds / 3600.0).round(), "hour")
    };
    let plural = if count > 1.0 { "s" } else { "" };

    format!("About {count:.0} {unit}{plural} left")
}

impl Widget for ProgressDialog {
    /// Returns the dialog's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the dialog's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the dialog to a screen reader: its title, and its message.
    ///
    /// # Returns
    ///
    /// The dialog's role, name, description, and state.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog);

        if let Some(task) = &self.task {
            let task = task.borrow();

            info = info.with_name(&task.title);
            info.description = task.message.clone();
        }

        info
    }

    /// Fills the dialog and draws its one-pixel border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the dialog.
    fn paint(&self, p: &mut dyn Painter) {
        if self.open {
            paint::fill(p, self.style().background.unwrap_or(self.get_color()));
            paint::border(p, self.get_size(), Color::BLACK, 1);
        }
    }

    /// Counts the task's time on each frame, and asks for the parts to be arranged when the
    /// dialog is due, has something new to show, or should close.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Asks for the next tick.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::Tick { elapsed } = event else {
            return Propagation::Continue;
        };
        let Some(task) = self.task.clone() else {
            return Propagation::Continue;
        };

        // The first tick's time was spent before the task started.
        if std::mem::replace(&mut self.ticked, true) {
            self.elapsed = self.elapsed.saturating_add(*elapsed);
        }

        let estimated = self.update_estimate();
        let task = task.borrow();
        let due = !self.open && self.elapsed >= task.delay;

        if task.finished || due || (self.open && (task.changed || estimated)) {
            self.request_arrange_parts();
        }

        // A finished task's open dialog keeps ticking until it has closed.
        if !task.finished || self.open {
            ctx.request_animation();
        }

        Propagation::Continue
    }

    /// Writes the Cancel caption again in the new language before the next frame.
    ///
    /// # Arguments
    ///
    /// * `_old` - Unused; captions are written in the current locale.
    fn locale_changed(&mut self, _old: &Locale) {
        self.request_arrange_parts();
    }

    /// Returns the dialog as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the dialog as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ProgressDialog {
    /// Creates the title bar, the message, the bar, the time remaining, and Cancel, all hidden.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = BoxedLabel::new("").border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        title.set_hidden(true);
        parts.add("title", title);

        let mut message = Text::new("");

        message.set_color(self.get_color());
        message.set_hidden(true);
        parts.add("message", message);

        let mut bar = ProgressBar::new(1.0);

        bar.set_hidden(true);
        parts.add("bar", bar);

        let mut time = Text::new("");

        time.set_color(self.get_color());
        time.set_font_color(TIME_COLOR);
        time.set_hidden(true);
        parts.add("time", time);

        let mut cancel = Button::new(self.caption.clone()).cancel_action();

        cancel.set_hidden(true);
        parts.add("cancel", cancel);
    }

    /// Returns the dialog's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the dialog's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Opens the dialog once the delay has passed, shows what the task last said, and closes the
    /// dialog once the task has finished.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `ctx` - Dismisses the dialog.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let caption = strings::text(strings::CANCEL);

        if caption != self.caption {
            // A caption the application changed is its own, and stays.
            if let Some(button) = self
                .parts
                .get("cancel")
                .and_then(|id| cache.get_as_mut::<Button>(id))
                && button.get_text() == self.caption
            {
                button.set_text(caption.clone());
            }

            self.caption = caption;
        }

        let Some(task) = self.task.clone() else {
            return;
        };
        let (finished, delay) = {
            let task = task.borrow();

            (task.finished, task.delay)
        };
        let id = self.get_id();

        if finished {
            if !self.open {
                self.set_hidden(true);
            } else if cache.top_modal() == Some(id) {
                // Another dialog above this one would be the one to close, so wait for it.
                self.open = false;
                self.set_parts_hidden(cache, true);
                ctx.emit(Event::Engine(EngineEvent::DialogDismissRequested { id }));
            }

            return;
        }

        if !self.open {
            if self.elapsed < delay {
                return;
            }

            self.set_size(size(WIDTH, HEIGHT));
            self.set_parts_hidden(cache, false);
            self.center(cache);

            // This dialog is not open, so it can always be opened.
            if cache.open_modal(id).is_err() {
                return;
            }

            self.open = true;
        }

        self.show_task(cache);
        self.center(cache);
    }

    /// Mirrors the parts in a right-to-left dialog.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the title bar across the top, the message, bar, and time under it, and Cancel at
    /// the lower right.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let top = TITLE_HEIGHT as i32;
        let line = |y, height| Rect::new(MARGIN, top + y, CONTENT_WIDTH, height);

        [
            ("title", Rect::new(0, 0, WIDTH, TITLE_HEIGHT)),
            ("message", line(14, 20)),
            ("bar", line(42, 16)),
            ("time", line(66, 16)),
            ("cancel", Rect::new(262, top + 80, 80, 26)),
        ]
        .into_iter()
        .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
        .collect()
    }

    /// Records that Cancel was pressed, and tells the application.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts [`CancelRequested`].
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if self.parts.name_of(part) != Some("cancel") || !matches!(event, Event::Clicked { .. }) {
            return;
        }

        let Some(task) = &self.task else {
            return;
        };
        let mut task = task.borrow_mut();

        if task.cancelled || task.finished {
            return;
        }

        task.cancelled = true;
        task.changed = true;
        drop(task);

        self.estimate.clear();
        self.request_arrange_parts();
        ctx.post(
            EventTarget::ApplicationOnly,
            CancelRequested { id: self.get_id() },
        );
    }
}

/// Callbacks for progress dialog events, registered by dialog ID.
pub trait ProgressDialogCallbacks<S> {
    /// Registers a callback that runs when Cancel is pressed on a progress dialog.  It stays
    /// registered for every later task the same dialog shows.
    ///
    /// # Arguments
    ///
    /// * `id` - The progress dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the dialog's ID.
    fn on_cancel<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> ProgressDialogCallbacks<S> for Engine<S> {
    /// See [`ProgressDialogCallbacks::on_cancel`].
    ///
    /// # Arguments
    ///
    /// * `id` - The progress dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the dialog's ID.
    fn on_cancel<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<CancelRequested, _>(move |state, ui, _source, request| {
            if request.id == id {
                callback(state, ui, id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_is_worded_by_its_size() {
        assert_eq!(time_left(0.0), "About 1 second left");
        assert_eq!(time_left(41.2), "About 42 seconds left");
        assert_eq!(time_left(70.0), "About 1 minute left");
        assert_eq!(time_left(600.0), "About 10 minutes left");
        assert_eq!(time_left(3600.0), "About 1 hour left");
        assert_eq!(time_left(9000.0), "About 3 hours left");
    }
}
