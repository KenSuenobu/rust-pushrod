// Progress Dialog Page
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

//! The Progress Dialog page: three pretend tasks.  "Export" writes 40 pages and shows the time
//! left, "Prepare" does not know how long it will take at first, and "Quick Task" ends before its
//! dialog would appear.  A line at the bottom reports how the task ended.

use std::sync::LazyLock;
use std::time::Duration;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::layout::LayoutParams;
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::progress_dialog::{ProgressDialog, ProgressHandle};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseUi};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("progress_dialog.rs")));

/// The buttons' labels, one for each pretend task.
const BUTTONS: [&str; 3] = ["Export...", "Prepare...", "Quick Task"];

/// How long each pretend task takes.
const LENGTHS: [Duration; 3] = [
    Duration::from_secs(8),
    Duration::from_secs(4),
    Duration::from_millis(200),
];

/// Does a pretend task a little on each frame, as a timer or idle callback would in an
/// application.  It draws nothing.
#[derive(Debug)]
struct Worker {
    core: WidgetCore,
    /// The task being done: which button started it, its dialog's handle, and how long it has
    /// run.
    task: Option<(usize, ProgressHandle, Duration)>,
    /// How the last task ended.
    outcome: &'static str,
}

impl Worker {
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        core.set_event_mask(EventMask::TIMER);

        Self {
            core,
            task: None,
            outcome: "",
        }
    }
}

impl Widget for Worker {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    /// Moves the task on, and reports its end with `EditingFinished`.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::Tick { elapsed } = event else {
            return Propagation::Continue;
        };
        let Some((kind, progress, ran)) = &mut self.task else {
            return Propagation::Continue;
        };

        *ran += *elapsed;

        let done = ran.as_secs_f64() / LENGTHS[*kind].as_secs_f64();

        if progress.cancelled() || done >= 1.0 {
            self.outcome = if progress.cancelled() {
                "Canceled."
            } else {
                "Done."
            };
            progress.finish();
            self.task = None;
            ctx.emit(Event::EditingFinished { id: self.get_id() });
        } else {
            match *kind {
                0 => {
                    let page = (done * 40.0) as u32 + 1;

                    progress.set_progress(Some(done));
                    progress.set_message(format!("Writing page {page} of 40..."));
                }
                // Busy for the first half, while the amount of work is still unknown.
                1 if done >= 0.5 => {
                    progress.set_progress(Some(done * 2.0 - 1.0));
                    progress.set_message("Copying...");
                }
                _ => {}
            }

            ctx.request_animation();
        }

        Propagation::Continue
    }
}

/// Starts the task a button asks for, unless one is running.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `kind` - Which of [`BUTTONS`] was clicked.
/// * `worker` - The page's worker.
fn run(ui: &mut ShowcaseUi<'_>, kind: usize, worker: WidgetId) {
    if ui
        .get::<Worker>(worker)
        .is_none_or(|worker| worker.task.is_some())
    {
        return;
    }

    let title = ["Exporting", "Preparing", "Saving"][kind];
    let progress = ProgressDialog::start(ui, title, "Preparing...");

    progress.set_time_left(kind == 0);

    // The dialog places itself; the window's row must leave it alone.
    if let Some(dialog) = ui.widgets().get_mut(progress.id()) {
        dialog.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }

    if let Some(worker) = ui.get_mut::<Worker>(worker) {
        worker.task = Some((kind, progress, Duration::ZERO));
    }

    ui.widgets().request_animation(worker);
}

/// The Progress Dialog page.
#[derive(Debug)]
pub struct ProgressDialogPage;

impl Page for ProgressDialogPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Progress Dialog"`.
    fn name(&self) -> &'static str {
        "Progress Dialog"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.progress_dialog"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.progress_dialog"]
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
        "A modal dialog with a progress bar and Cancel, shown only for long tasks."
    }

    /// Builds the page: a button for each pretend task and a line reporting how it ended.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 100));

        label(ui, root, 10, 10, 440, "Run a task:");

        for (index, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + 130 * index as i32, 34)
                .size(120, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No task has run yet.").at(10, 74).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));
        ui.widgets().add_child(root, Box::new(Worker::new()));

        root
    }

    /// Starts a task when one of the page's buttons is clicked, and reports how it ended.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (Event::Clicked { id, .. } | Event::EditingFinished { id }) = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let Some(worker) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Worker>(id).is_some())
        else {
            return;
        };

        if *id == worker {
            let outcome = ui.get::<Worker>(worker).map_or("", |w| w.outcome);
            let status = children
                .iter()
                .rev()
                .copied()
                .find(|&id| ui.get::<Text>(id).is_some());

            if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                status.set_text(outcome.to_string());
            }
        } else if let Some(kind) = ui
            .get::<Button>(*id)
            .map(Button::get_text)
            .and_then(|text| BUTTONS.iter().position(|&name| name == text))
        {
            run(ui, kind, worker);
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
