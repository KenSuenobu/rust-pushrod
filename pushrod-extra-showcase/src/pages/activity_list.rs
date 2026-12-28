// Activity List Page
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

//! The Activity List page: the roadmap mockup's jobs, run by a demo feed that stands in for the
//! application's workers.  The feed moves the running jobs on each frame, starts waiting jobs as
//! running ones finish, fails `backup.tar` part way, and acts on the requests the list's buttons
//! leave in the model.  "Add Jobs" adds the mockup's jobs again, "1,000 Jobs" adds a thousand
//! running jobs at once, and "On a Thread" runs three jobs on a thread of their own.  A line at
//! the bottom shows the request made last.

use std::sync::LazyLock;
use std::time::Duration;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::paint::Painter;
use pushrod::resource::image_list::icon;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::activity_list::{
    ActivityList, ActivityModel, Job, JobId, JobRequest, JobRequested, JobState,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("activity_list.rs")));

/// The buttons, left to right: their labels.
const BUTTONS: [&str; 3] = ["Add Jobs", "1,000 Jobs", "On a Thread"];

/// The most jobs of the sample the feed runs at once; the rest wait.
const RUNNING_AT_ONCE: usize = 2;

/// How long the busy build takes.
const BUILD_TIME: Duration = Duration::from_secs(6);

/// How far `backup.tar` gets before its connection drops, the first time.
const BACKUP_FAILS_AT: f64 = 0.6;

/// How many jobs "1,000 Jobs" adds.
const BULK_JOBS: usize = 1000;

/// A job the feed runs: how big it is and how fast it goes.
#[derive(Debug, Clone)]
struct Sim {
    /// The job in the model.
    id: JobId,
    /// Its size, in megabytes; `0.0` for the busy build, which has no size.
    size_mb: f64,
    /// How much of it is done each second, as a fraction.
    rate: f64,
    /// The fraction at which it fails, or `None` if it never does.
    fails_at: Option<f64>,
    /// How long the busy build has run.
    busy: Duration,
}

/// Stands in for the application's workers: on each frame it acts on the requests the list left
/// in the model, moves the running jobs on, and starts waiting ones.  It draws nothing.
#[derive(Debug)]
struct Feeder {
    core: WidgetCore,
    /// The jobs, shared with the list.
    model: ActivityModel,
    /// The jobs the feed runs.
    sims: Vec<Sim>,
}

impl Feeder {
    fn new(model: ActivityModel) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        core.set_event_mask(EventMask::TIMER);

        Self {
            core,
            model,
            sims: Vec::new(),
        }
    }

    /// Adds the mockup's jobs: an upload, a build, a download that waits, and an upload that
    /// fails part way.
    fn add_sample(&mut self) {
        let jobs = [
            (
                Job::new("report.pdf").icon(icon("arrow-up")),
                85.0,
                0.08,
                None,
            ),
            (
                Job::new("Build contact-dialog")
                    .icon(icon("settings"))
                    .detail("Compiling 40 crates")
                    .progress(None)
                    .pausable(false),
                0.0,
                0.0,
                None,
            ),
            (
                Job::new("photos.zip").icon(icon("arrow-down")),
                240.0,
                0.12,
                None,
            ),
            (
                Job::new("backup.tar").icon(icon("arrow-up")),
                4096.0,
                0.15,
                Some(BACKUP_FAILS_AT),
            ),
        ];

        for (job, size_mb, rate, fails_at) in jobs {
            let job = if size_mb > 0.0 {
                job.detail(format!("0 MB of {size_mb:.0} MB"))
            } else {
                job
            };

            self.sims.push(Sim {
                id: self.model.add(job),
                size_mb,
                rate,
                fails_at,
                busy: Duration::ZERO,
            });
        }
    }

    /// Adds a thousand running jobs, each at its own speed.
    fn add_bulk(&mut self) {
        for n in 0..BULK_JOBS {
            let size_mb = 10.0 + (n % 50) as f64;
            let job = Job::new(format!("file-{n:04}.bin"))
                .detail(format!("0 MB of {size_mb:.0} MB"))
                .state(JobState::Running);

            self.sims.push(Sim {
                id: self.model.add(job),
                size_mb,
                rate: 0.05 + (n % 17) as f64 * 0.01,
                fails_at: None,
                busy: Duration::ZERO,
            });
        }
    }

    /// Acts on a request the list left for a job, as a worker would.
    ///
    /// # Arguments
    ///
    /// * `at` - The job's place among the feed's jobs.
    /// * `request` - What the list asked.
    fn act(&mut self, at: usize, request: JobRequest) {
        let sim = &mut self.sims[at];
        let state = match request {
            JobRequest::Pause => JobState::Paused,
            JobRequest::Resume => JobState::Running,
            JobRequest::Cancel => JobState::Cancelled,
            JobRequest::Retry => {
                // Retried, the upload gets through.
                sim.fails_at = None;
                sim.busy = Duration::ZERO;
                self.model
                    .set_progress(sim.id, (sim.size_mb > 0.0).then_some(0.0), "", None);
                JobState::Waiting
            }
        };

        self.model.set_state(sim.id, state);
    }

    /// Moves every job on by a frame.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - The time since the last frame.
    fn step(&mut self, elapsed: Duration) {
        for at in 0..self.sims.len() {
            if let Some(request) = self.model.take_request(self.sims[at].id) {
                self.act(at, request);
            }
        }

        let states: Vec<Option<Job>> = self.sims.iter().map(|s| self.model.get(s.id)).collect();
        let mut running = states
            .iter()
            .flatten()
            .filter(|job| job.state == JobState::Running)
            .count();

        for (sim, job) in self.sims.iter_mut().zip(states) {
            let Some(job) = job else {
                continue;
            };

            match job.state {
                JobState::Waiting if running < RUNNING_AT_ONCE => {
                    running += 1;
                    self.model.set_state(sim.id, JobState::Running);
                }
                JobState::Running if sim.size_mb == 0.0 => {
                    sim.busy += elapsed;

                    if sim.busy >= BUILD_TIME {
                        self.model.set_state(sim.id, JobState::Done);
                    }
                }
                JobState::Running => Self::advance(&self.model, sim, &job, elapsed),
                _ => {}
            }
        }
    }

    /// Moves a running job with a size on: its progress, detail, speed, and time left, and it is
    /// done, or failed, when it gets there.
    ///
    /// # Arguments
    ///
    /// * `model` - The jobs.
    /// * `sim` - The job's speed and size.
    /// * `job` - The job as it is.
    /// * `elapsed` - The time since the last frame.
    fn advance(model: &ActivityModel, sim: &Sim, job: &Job, elapsed: Duration) {
        let done = (job.progress.unwrap_or(0.0) + sim.rate * elapsed.as_secs_f64()).min(1.0);

        if sim.fails_at.is_some_and(|at| done >= at) {
            model.fail(sim.id, "Connection reset by peer");
            return;
        }

        let left = Duration::from_secs_f64((1.0 - done) / sim.rate);

        model.update(sim.id, |job| {
            job.progress = Some(done);
            job.detail = format!("{:.0} MB of {:.0} MB", sim.size_mb * done, sim.size_mb);
            job.speed = format!("{:.1} MB/s", sim.size_mb * sim.rate);
            job.remaining = Some(left);
        });

        if done >= 1.0 {
            model.set_state(sim.id, JobState::Done);
        }
    }

    /// Returns whether any job the feed runs is unfinished.
    ///
    /// # Returns
    ///
    /// `true` while one waits, runs, or is paused.
    fn is_busy(&self) -> bool {
        self.sims.iter().any(|sim| {
            self.model.get(sim.id).is_some_and(|job| {
                matches!(
                    job.state,
                    JobState::Waiting | JobState::Running | JobState::Paused
                )
            })
        })
    }
}

impl Widget for Feeder {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    /// Moves the jobs on, and asks for another frame while any is unfinished.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::Tick { elapsed } = event else {
            return Propagation::Continue;
        };

        self.step(*elapsed);

        if self.is_busy() {
            ctx.request_animation();
        }

        Propagation::Continue
    }
}

/// Runs three jobs on a thread of its own, the way an application's worker would: it reports
/// progress through the shared model and honors the list's Pause, Resume, and Cancel.
///
/// # Arguments
///
/// * `model` - The jobs, shared with the list.
fn run_on_a_thread(model: &ActivityModel) {
    let ids: Vec<JobId> = (1..=3)
        .map(|n| {
            model.add(
                Job::new(format!("thread-{n}.log"))
                    .detail("On a worker thread")
                    .state(JobState::Running),
            )
        })
        .collect();
    let model = model.clone();

    std::thread::spawn(move || {
        let mut done = [0.0_f64; 3];

        while ids.iter().any(|&id| {
            model
                .get(id)
                .is_some_and(|job| !matches!(job.state, JobState::Done | JobState::Cancelled))
        }) {
            for (n, &id) in ids.iter().enumerate() {
                match model.take_request(id) {
                    Some(JobRequest::Pause) => {
                        model.set_state(id, JobState::Paused);
                    }
                    Some(JobRequest::Resume) => {
                        model.set_state(id, JobState::Running);
                    }
                    Some(JobRequest::Cancel) => {
                        model.set_state(id, JobState::Cancelled);
                    }
                    _ => {}
                }

                if model
                    .get(id)
                    .is_some_and(|job| job.state == JobState::Running)
                {
                    done[n] = (done[n] + 0.01 * (n + 1) as f64).min(1.0);
                    model.set_progress(id, Some(done[n]), "On a thread", None);

                    if done[n] >= 1.0 {
                        model.set_state(id, JobState::Done);
                    }
                }
            }

            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

/// The Activity List page.
#[derive(Debug)]
pub struct ActivityListPage;

impl Page for ActivityListPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Activity List"`.
    fn name(&self) -> &'static str {
        "Activity List"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.activity_list"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.activity_list"]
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
        "Rows of jobs with live progress, speed, and time left, and Pause, Resume, Cancel, and Retry."
    }

    /// Builds the page: an activity list running the mockup's jobs, buttons that add more, and a
    /// line showing the request made last.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 360));

        label(
            ui,
            root,
            10,
            10,
            460,
            "Pause, cancel, and retry; Space, Delete, and Return work on the selected row.",
        );

        // The rows' icons come from Pushrod's icon set.
        pushrod_icons::install(16);

        let model = ActivityModel::new();
        let list = ActivityList::new(model.clone()).at(10, 36).size(460, 248);
        let mut feeder = Feeder::new(model);

        feeder.add_sample();

        let list = ui.widgets().add_child(root, Box::new(list));

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 110, 294).size(104, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No request yet.").at(10, 330).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        let feeder = ui.widgets().add_child(root, Box::new(feeder));

        ui.widgets().request_animation(feeder);
        ui.widgets().request_animation(list);

        root
    }

    /// Follows the buttons, which add jobs and start the feed and the list again, and shows each
    /// request on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let list = children
            .iter()
            .copied()
            .find(|&id| ui.get::<ActivityList>(id).is_some());
        let feeder = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Feeder>(id).is_some());
        let (Some(list), Some(feeder)) = (list, feeder) else {
            return;
        };

        match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };
                let Some(feed) = ui.get_mut::<Feeder>(feeder) else {
                    return;
                };

                match name.as_str() {
                    "Add Jobs" => feed.add_sample(),
                    "1,000 Jobs" => feed.add_bulk(),
                    "On a Thread" => run_on_a_thread(&feed.model),
                    _ => return,
                }

                ui.widgets().request_animation(feeder);
                ui.widgets().request_animation(list);
            }
            Event::Custom(custom) => {
                let Some(requested) = custom.payload::<JobRequested>() else {
                    return;
                };
                let title = ui
                    .get::<ActivityList>(list)
                    .and_then(|list| list.model().get(requested.job))
                    .map(|job| job.title)
                    .unwrap_or_default();
                let status = children
                    .into_iter()
                    .rev()
                    .find(|&id| ui.get::<Text>(id).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(format!("{:?}: {title}", requested.request));
                }
            }
            _ => {}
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
