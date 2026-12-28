// Activity List Model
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

//! The jobs an [`ActivityList`](super::ActivityList) shows: [`Job`], its [`JobState`], and the
//! shared, thread-safe [`ActivityModel`] the application updates.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use pushrod::engine::Sender;
use pushrod::event::EventTarget;

/// Identifies a job in an [`ActivityModel`], from the moment it is added until it is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(u64);

/// Where a job is in its life.  The list groups rows by it (see [`JobGroup`]) and offers the
/// buttons it allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum JobState {
    /// Not started yet: offers Cancel.
    #[default]
    Waiting,
    /// Working: offers Pause (if the job is pausable) and Cancel.
    Running,
    /// Stopped by a Pause, and can go on: offers Resume and Cancel.
    Paused,
    /// Finished successfully: offers nothing.
    Done,
    /// Stopped by an error, whose reason is in [`Job::reason`]: offers Retry (if the job is
    /// retryable).
    Failed,
    /// Stopped by a Cancel: offers Retry (if the job is retryable).
    Cancelled,
}

impl JobState {
    /// Returns the group a job in this state is shown under.
    ///
    /// # Returns
    ///
    /// Running and paused jobs are [`JobGroup::Running`], cancelled ones [`JobGroup::Done`].
    pub(crate) fn group(self) -> JobGroup {
        match self {
            JobState::Running | JobState::Paused => JobGroup::Running,
            JobState::Waiting => JobGroup::Waiting,
            JobState::Done | JobState::Cancelled => JobGroup::Done,
            JobState::Failed => JobGroup::Failed,
        }
    }

    /// Returns whether the job has stopped for good, unless retried.
    ///
    /// # Returns
    ///
    /// `true` for done, failed, and cancelled jobs.
    pub(crate) fn is_finished(self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Failed | JobState::Cancelled
        )
    }
}

/// The groups of rows, in the order the list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobGroup {
    /// Running and paused jobs.
    Running,
    /// Jobs not started yet.
    Waiting,
    /// Finished and cancelled jobs; its header has a Clear button.
    Done,
    /// Failed jobs; its header has a Clear button.
    Failed,
}

impl JobGroup {
    /// Every group, in the order the list shows them.
    pub(crate) const ALL: [JobGroup; 4] = [
        JobGroup::Running,
        JobGroup::Waiting,
        JobGroup::Done,
        JobGroup::Failed,
    ];

    /// Returns the title of the group's header.
    ///
    /// # Returns
    ///
    /// `Running`, `Waiting`, `Done`, or `Failed`.
    pub(crate) fn title(self) -> &'static str {
        match self {
            JobGroup::Running => "Running",
            JobGroup::Waiting => "Waiting",
            JobGroup::Done => "Done",
            JobGroup::Failed => "Failed",
        }
    }

    /// Returns whether the group's rows are finished, so its header offers Clear.
    ///
    /// # Returns
    ///
    /// `true` for [`JobGroup::Done`] and [`JobGroup::Failed`].
    pub(crate) fn is_clearable(self) -> bool {
        matches!(self, JobGroup::Done | JobGroup::Failed)
    }
}

/// What a row's button asks of the application.  The list never changes a job's state itself:
/// the application reads the request and changes the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobRequest {
    /// Stop a running job for now.
    Pause,
    /// Go on with a paused job.
    Resume,
    /// Stop a waiting, running, or paused job for good.
    Cancel,
    /// Start a failed or cancelled job again.
    Retry,
}

impl JobRequest {
    /// Returns the label of the request's button.
    ///
    /// # Returns
    ///
    /// `Pause`, `Resume`, `Cancel`, or `Retry`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            JobRequest::Pause => "Pause",
            JobRequest::Resume => "Resume",
            JobRequest::Cancel => "Cancel",
            JobRequest::Retry => "Retry",
        }
    }
}

/// One job: what a row of the list shows.
///
/// Make one with [`Job::new`] and its builder methods, add it with [`ActivityModel::add`], and
/// change it later with [`ActivityModel::update`] or the model's shortcuts.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::activity_list::{Job, JobState};
///
/// let job = Job::new("report.pdf").detail("34 MB of 85 MB").state(JobState::Running);
///
/// assert_eq!(job.title, "report.pdf");
/// assert_eq!(job.progress, Some(0.0));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Job {
    /// The first line of the row, in bold: what the job works on.
    pub title: String,
    /// The second line: what it has done so far, such as `34 MB of 85 MB`.
    pub detail: String,
    /// An image path or icon reference drawn before the title, or `None` for no icon.
    pub icon: Option<String>,
    /// Where the job is in its life.
    pub state: JobState,
    /// How far along it is, from `0.0` to `1.0`, or `None` when that is unknown, which shows a
    /// busy bar.
    pub progress: Option<f64>,
    /// How fast it goes, as the application words it, such as `4.2 MB/s`; empty for none.
    pub speed: String,
    /// About how long it still needs, or `None` when unknown.
    pub remaining: Option<Duration>,
    /// Why it failed, shown in place of the progress bar while failed.
    pub reason: String,
    /// Whether a running job offers Pause.
    pub pausable: bool,
    /// Whether a failed or cancelled job offers Retry.
    pub retryable: bool,
}

impl Job {
    /// Creates a waiting job, with no progress yet, that can be paused and retried.
    ///
    /// # Arguments
    ///
    /// * `title` - What the job works on, such as a file name.
    ///
    /// # Returns
    ///
    /// The job.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: String::new(),
            icon: None,
            state: JobState::Waiting,
            progress: Some(0.0),
            speed: String::new(),
            remaining: None,
            reason: String::new(),
            pausable: true,
            retryable: true,
        }
    }

    /// Sets the second line of the row.
    ///
    /// # Arguments
    ///
    /// * `detail` - Such as `34 MB of 85 MB`.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Sets the icon drawn before the title.
    ///
    /// # Arguments
    ///
    /// * `path` - An image file or icon reference, such as `icon:download`.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<String>) -> Self {
        self.icon = Some(path.into()).filter(|path: &String| !path.is_empty());
        self
    }

    /// Sets the job's state.
    ///
    /// # Arguments
    ///
    /// * `state` - Where the job is in its life.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn state(mut self, state: JobState) -> Self {
        self.state = state;
        self
    }

    /// Sets how far along the job is.
    ///
    /// # Arguments
    ///
    /// * `progress` - From `0.0` to `1.0` (clamped), or `None` for a busy bar.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn progress(mut self, progress: Option<f64>) -> Self {
        self.progress = clamp_progress(progress);
        self
    }

    /// Sets whether a running job offers Pause; jobs that cannot stop halfway, such as builds,
    /// don't.
    ///
    /// # Arguments
    ///
    /// * `pausable` - `false` hides Pause.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn pausable(mut self, pausable: bool) -> Self {
        self.pausable = pausable;
        self
    }

    /// Sets whether a failed or cancelled job offers Retry.
    ///
    /// # Arguments
    ///
    /// * `retryable` - `false` hides Retry.
    ///
    /// # Returns
    ///
    /// The job, for chaining.
    #[must_use]
    pub fn retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    /// Returns the requests the job's buttons make, left to right.
    ///
    /// # Returns
    ///
    /// At most two requests.
    pub(crate) fn requests(&self) -> Vec<JobRequest> {
        match self.state {
            JobState::Running if self.pausable => vec![JobRequest::Pause, JobRequest::Cancel],
            JobState::Running | JobState::Waiting => vec![JobRequest::Cancel],
            JobState::Paused => vec![JobRequest::Resume, JobRequest::Cancel],
            JobState::Failed | JobState::Cancelled if self.retryable => vec![JobRequest::Retry],
            JobState::Done | JobState::Failed | JobState::Cancelled => Vec::new(),
        }
    }
}

/// Keeps a progress fraction between `0.0` and `1.0`; a value that is not a number is unknown.
///
/// # Arguments
///
/// * `progress` - The fraction, or `None`.
///
/// # Returns
///
/// The clamped fraction, or `None`.
fn clamp_progress(progress: Option<f64>) -> Option<f64> {
    progress
        .filter(|fraction| !fraction.is_nan())
        .map(|fraction| fraction.clamp(0.0, 1.0))
}

/// The custom event a model posts through its [`Sender`] when it changes, so the lists showing
/// it look again.  It carries the model's identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModelChanged(pub(crate) usize);

/// What the model's lock guards.
#[derive(Debug, Default)]
struct Jobs {
    /// The number the next job gets.
    next: u64,
    /// The jobs, in the order they were added.
    list: Vec<(JobId, Job)>,
    /// The newest request made of each job and not yet taken.
    requests: Vec<(JobId, JobRequest)>,
}

/// The state every clone of a model shares.
#[derive(Debug, Default)]
struct Shared {
    /// The jobs and the requests.
    jobs: Mutex<Jobs>,
    /// Goes up by one with each change, so a list can tell whether to look again.
    revision: AtomicU64,
    /// Whether a change was posted that no list has looked at yet; later changes don't post again.
    notified: AtomicBool,
    /// Wakes the run loop when the model changes, once connected.
    sender: Mutex<Option<Sender>>,
}

/// The jobs an [`ActivityList`](super::ActivityList) shows, shared with the application.
///
/// Every clone is the same model: keep one in the application, or in each worker thread, and
/// give one to the list.  It is `Send` and `Sync`, so any thread may add, change, and remove
/// jobs.  Give it the engine's [`Sender`] with [`connect`](Self::connect) and a change made on any
/// thread wakes the run loop so the list redraws; many changes in one frame wake it once.
///
/// The list's buttons never change a job: they leave a request that a worker takes with
/// [`take_request`](Self::take_request), and post
/// [`JobRequested`](super::JobRequested) for callbacks on the UI thread.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::activity_list::{ActivityModel, Job, JobState};
///
/// let model = ActivityModel::new();
/// let job = model.add(Job::new("report.pdf"));
/// let worker = model.clone();
///
/// std::thread::spawn(move || {
///     worker.set_state(job, JobState::Running);
///     worker.set_progress(job, Some(0.4), "4.2 MB/s", None);
/// })
/// .join()
/// .unwrap();
///
/// assert_eq!(model.get(job).unwrap().progress, Some(0.4));
/// ```
#[derive(Debug, Clone, Default)]
pub struct ActivityModel {
    /// The state every clone shares.
    shared: Arc<Shared>,
}

impl ActivityModel {
    /// Creates an empty model, connected to no engine.
    ///
    /// # Returns
    ///
    /// The model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the model wake the run loop when it changes, from any thread.  Every clone of the
    /// model uses it; connecting again replaces it.
    ///
    /// Without it, a list still sees changes on each animation tick while a job is unfinished,
    /// and whenever it gets an event; a change made while every job is finished then shows at
    /// the list's next event (`request_animation` on the list gives it one).
    ///
    /// # Arguments
    ///
    /// * `sender` - The engine's sender, from `Engine::sender`.
    pub fn connect(&self, sender: Sender) {
        *lock(&self.shared.sender) = Some(sender);
        self.shared.notified.store(false, Ordering::Release);
    }

    /// Adds a job at the end of its group.
    ///
    /// # Arguments
    ///
    /// * `job` - The job.
    ///
    /// # Returns
    ///
    /// The job's ID, used to change it later.
    pub fn add(&self, mut job: Job) -> JobId {
        job.progress = clamp_progress(job.progress);

        let id = {
            let mut jobs = self.jobs();
            let id = JobId(jobs.next);

            jobs.next += 1;
            jobs.list.push((id, job));
            id
        };

        self.changed();
        id
    }

    /// Changes a job in place.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `change` - Called with the job, under the model's lock: keep it short.
    ///
    /// # Returns
    ///
    /// `false` if the model has no such job.
    pub fn update(&self, id: JobId, change: impl FnOnce(&mut Job)) -> bool {
        let found = {
            let mut jobs = self.jobs();

            match jobs.list.iter_mut().find(|(job_id, _)| *job_id == id) {
                Some((_, job)) => {
                    change(job);
                    job.progress = clamp_progress(job.progress);
                    true
                }
                None => false,
            }
        };

        if found {
            self.changed();
        }

        found
    }

    /// Reports how far a job is: the usual call of a worker as it goes.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `progress` - From `0.0` to `1.0`, or `None` for a busy bar.
    /// * `speed` - Such as `4.2 MB/s`; empty for none.
    /// * `remaining` - About how long the job still needs, or `None` when unknown.
    ///
    /// # Returns
    ///
    /// `false` if the model has no such job.
    pub fn set_progress(
        &self,
        id: JobId,
        progress: Option<f64>,
        speed: &str,
        remaining: Option<Duration>,
    ) -> bool {
        self.update(id, |job| {
            job.progress = progress;
            speed.clone_into(&mut job.speed);
            job.remaining = remaining;
        })
    }

    /// Moves a job to another state, and so, perhaps, to another group.  A job that leaves the
    /// failed state forgets its reason.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `state` - The new state.
    ///
    /// # Returns
    ///
    /// `false` if the model has no such job.
    pub fn set_state(&self, id: JobId, state: JobState) -> bool {
        self.update(id, |job| {
            job.state = state;

            if state != JobState::Failed {
                job.reason.clear();
            }
        })
    }

    /// Marks a job failed, with the reason its row shows.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `reason` - Why, such as `Connection reset by peer`.
    ///
    /// # Returns
    ///
    /// `false` if the model has no such job.
    pub fn fail(&self, id: JobId, reason: &str) -> bool {
        self.update(id, |job| {
            job.state = JobState::Failed;
            reason.clone_into(&mut job.reason);
        })
    }

    /// Removes a job, and any request made of it.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    ///
    /// # Returns
    ///
    /// The job, or `None` if the model had no such job.
    pub fn remove(&self, id: JobId) -> Option<Job> {
        let removed = {
            let mut jobs = self.jobs();
            let at = jobs.list.iter().position(|(job_id, _)| *job_id == id);

            jobs.requests.retain(|(job_id, _)| *job_id != id);
            at.map(|at| jobs.list.remove(at).1)
        };

        if removed.is_some() {
            self.changed();
        }

        removed
    }

    /// Removes the finished jobs of a group, as its Clear button does.  Only finished jobs can be
    /// cleared: the running and waiting groups lose nothing.
    ///
    /// # Arguments
    ///
    /// * `group` - [`JobGroup::Done`] or [`JobGroup::Failed`].
    ///
    /// # Returns
    ///
    /// The IDs of the jobs removed, in order; empty if none were.
    pub fn clear(&self, group: JobGroup) -> Vec<JobId> {
        let cleared: Vec<JobId> = {
            let mut jobs = self.jobs();
            let cleared: Vec<JobId> = jobs
                .list
                .iter()
                .filter(|(_, job)| job.state.is_finished() && job.state.group() == group)
                .map(|(id, _)| *id)
                .collect();

            jobs.list.retain(|(id, _)| !cleared.contains(id));
            jobs.requests.retain(|(id, _)| !cleared.contains(id));
            cleared
        };

        if !cleared.is_empty() {
            self.changed();
        }

        cleared
    }

    /// Returns a copy of a job.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    ///
    /// # Returns
    ///
    /// The job, or `None` if the model has no such job.
    pub fn get(&self, id: JobId) -> Option<Job> {
        self.jobs()
            .list
            .iter()
            .find(|(job_id, _)| *job_id == id)
            .map(|(_, job)| job.clone())
    }

    /// Returns the IDs of every job, in the order they were added.
    ///
    /// # Returns
    ///
    /// The IDs.
    pub fn ids(&self) -> Vec<JobId> {
        self.jobs().list.iter().map(|(id, _)| *id).collect()
    }

    /// Returns how many jobs the model holds.
    ///
    /// # Returns
    ///
    /// The count, in every state.
    pub fn len(&self) -> usize {
        self.jobs().list.len()
    }

    /// Returns whether the model holds no jobs.
    ///
    /// # Returns
    ///
    /// `true` when empty.
    pub fn is_empty(&self) -> bool {
        self.jobs().list.is_empty()
    }

    /// Takes the request a button made of a job, so a worker can act on it; each request is
    /// taken once, and a newer request replaces one not yet taken.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    ///
    /// # Returns
    ///
    /// The request, or `None` if none is waiting.
    pub fn take_request(&self, id: JobId) -> Option<JobRequest> {
        let mut jobs = self.jobs();
        let at = jobs.requests.iter().position(|(job_id, _)| *job_id == id)?;

        Some(jobs.requests.remove(at).1)
    }

    /// Leaves a request for a job, replacing one not yet taken.  The list calls it when a button
    /// is used.
    ///
    /// # Arguments
    ///
    /// * `id` - The job.
    /// * `request` - What is asked.
    pub(crate) fn request(&self, id: JobId, request: JobRequest) {
        let mut jobs = self.jobs();

        if !jobs.list.iter().any(|(job_id, _)| *job_id == id) {
            return;
        }

        jobs.requests.retain(|(job_id, _)| *job_id != id);
        jobs.requests.push((id, request));
    }

    /// Returns the model's revision, which goes up with each change.
    ///
    /// # Returns
    ///
    /// The revision.
    pub(crate) fn revision(&self) -> u64 {
        self.shared.revision.load(Ordering::Acquire)
    }

    /// Returns a copy of every job and the revision it was taken at, and lets the next change
    /// post again.
    ///
    /// # Returns
    ///
    /// The revision and the jobs, in the order they were added.
    pub(crate) fn snapshot(&self) -> (u64, Vec<(JobId, Job)>) {
        self.shared.notified.store(false, Ordering::Release);

        let jobs = self.jobs();

        (self.revision(), jobs.list.clone())
    }

    /// Returns the model's identity: the same for every clone, different for every model.
    ///
    /// # Returns
    ///
    /// The identity.
    pub(crate) fn key(&self) -> usize {
        Arc::as_ptr(&self.shared) as usize
    }

    /// Locks the jobs, going on even if a thread panicked while holding them.
    ///
    /// # Returns
    ///
    /// The guard.
    fn jobs(&self) -> MutexGuard<'_, Jobs> {
        lock(&self.shared.jobs)
    }

    /// Notes a change, and wakes the run loop if no wake-up is already waiting.
    fn changed(&self) {
        self.shared.revision.fetch_add(1, Ordering::AcqRel);

        let sender = lock(&self.shared.sender).clone();

        if let Some(sender) = sender
            && !self.shared.notified.swap(true, Ordering::AcqRel)
        {
            sender.post(EventTarget::Broadcast, ModelChanged(self.key()));
        }
    }
}

/// Locks a mutex, going on even if a thread panicked while holding it.
///
/// # Arguments
///
/// * `mutex` - The mutex.
///
/// # Returns
///
/// The guard.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_offers_the_buttons_its_job_allows() {
        let job = |state| Job::new("a").state(state);

        assert_eq!(
            job(JobState::Running).requests(),
            [JobRequest::Pause, JobRequest::Cancel]
        );
        assert_eq!(
            job(JobState::Running).pausable(false).requests(),
            [JobRequest::Cancel]
        );
        assert_eq!(
            job(JobState::Paused).requests(),
            [JobRequest::Resume, JobRequest::Cancel]
        );
        assert_eq!(job(JobState::Waiting).requests(), [JobRequest::Cancel]);
        assert_eq!(job(JobState::Failed).requests(), [JobRequest::Retry]);
        assert_eq!(job(JobState::Cancelled).requests(), [JobRequest::Retry]);
        assert!(job(JobState::Failed).retryable(false).requests().is_empty());
        assert!(job(JobState::Done).requests().is_empty());
    }

    #[test]
    fn states_fall_into_their_groups() {
        assert_eq!(JobState::Paused.group(), JobGroup::Running);
        assert_eq!(JobState::Cancelled.group(), JobGroup::Done);
        assert_eq!(JobState::Failed.group(), JobGroup::Failed);
        assert!(JobState::Cancelled.is_finished());
        assert!(!JobState::Paused.is_finished());
    }

    #[test]
    fn progress_is_kept_between_nothing_and_all() {
        let model = ActivityModel::new();
        let id = model.add(Job::new("a").progress(Some(3.0)));

        assert_eq!(model.get(id).unwrap().progress, Some(1.0));

        model.set_progress(id, Some(-1.0), "", None);
        assert_eq!(model.get(id).unwrap().progress, Some(0.0));

        model.set_progress(id, Some(f64::NAN), "", None);
        assert_eq!(model.get(id).unwrap().progress, None);
    }

    #[test]
    fn every_change_raises_the_revision_and_a_miss_does_not() {
        let model = ActivityModel::new();
        let before = model.revision();
        let id = model.add(Job::new("a"));

        assert!(model.revision() > before);

        let after = model.revision();

        assert!(!model.set_state(JobId(99), JobState::Running));
        assert_eq!(model.revision(), after);
        assert!(model.set_state(id, JobState::Running));
        assert!(model.revision() > after);
    }

    #[test]
    fn failing_keeps_a_reason_until_the_job_leaves_the_failed_state() {
        let model = ActivityModel::new();
        let id = model.add(Job::new("a"));

        model.fail(id, "Disk full");
        assert_eq!(model.get(id).unwrap().reason, "Disk full");

        model.set_state(id, JobState::Waiting);
        assert_eq!(model.get(id).unwrap().reason, "");
    }

    #[test]
    fn a_newer_request_replaces_one_not_yet_taken() {
        let model = ActivityModel::new();
        let id = model.add(Job::new("a"));

        model.request(id, JobRequest::Pause);
        model.request(id, JobRequest::Cancel);
        model.request(JobId(42), JobRequest::Retry);

        assert_eq!(model.take_request(id), Some(JobRequest::Cancel));
        assert_eq!(model.take_request(id), None);
        assert_eq!(model.take_request(JobId(42)), None);
    }

    #[test]
    fn clearing_removes_only_finished_jobs_of_the_group() {
        let model = ActivityModel::new();
        let done = model.add(Job::new("a").state(JobState::Done));
        let cancelled = model.add(Job::new("b").state(JobState::Cancelled));
        let failed = model.add(Job::new("c").state(JobState::Failed));
        let running = model.add(Job::new("d").state(JobState::Running));

        assert!(model.clear(JobGroup::Running).is_empty());
        assert_eq!(model.clear(JobGroup::Done), [done, cancelled]);
        assert_eq!(model.ids(), [failed, running]);
        assert_eq!(model.clear(JobGroup::Failed), [failed]);
        assert_eq!(model.len(), 1);
    }

    #[test]
    fn clones_share_one_model_with_one_key() {
        let model = ActivityModel::new();
        let clone = model.clone();

        clone.add(Job::new("a"));

        assert_eq!(model.len(), 1);
        assert_eq!(model.key(), clone.key());
        assert_ne!(model.key(), ActivityModel::new().key());
    }
}
