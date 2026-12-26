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

//! # Keeping projects in the browser
//!
//! What Chassis's window does about the [`BrowserStorage`]: a timer looks every [`TICK`] for
//! something to keep and for what the page left in the mailbox.
//!
//! * **As you work**, the unsaved edits are written as a draft, and the page is asked to copy the
//!   changed files to the browser's storage.  The status bar says where the project is
//!   ([`KEPT`]), or that it can't be kept ([`NOT_KEPT`]).
//! * **Reopening the page** brings back the last project, its open form and tab, and its unsaved
//!   edits ([`start`]).
//! * **A first visit**, with nothing kept yet, opens a small sample project, [`SAMPLE`]
//!   ([`open_sample`]).
//! * **Open** asks for a zip, and a zip dropped on the page opens the same way.  **Open Recent**
//!   lists the projects kept.
//! * **Other files** dropped on the page are added to the open project: PNG pictures as images,
//!   the rest as files.
//! * **Download Project** saves the project and gives it as a zip ([`download`]).
//! * After [`REMIND_AFTER`] of changes without a download, an alert offers one.
//!
//! On the desktop nothing starts this, except the tests: requests to the page then wait in
//! [`KeepState::requests`].
//!
//! ```mermaid
//! sequenceDiagram
//!     participant C as Chassis (every TICK)
//!     participant H as Home folder
//!     participant P as projects.js
//!     participant B as IndexedDB
//!     C->>H: draft, settings
//!     C->>P: keep, when a file changed
//!     P->>B: copy what changed
//!     P-->>C: kept, or why not (mailbox)
//! ```

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pushrod::engine::{Engine, Ui};
use pushrod_widgets::alert::{AlertExt, AlertKind};

use crate::app::{self, ChassisState};
use crate::code::view as code_view;
use crate::designer::inheritance::Snapshot;
use crate::editors::{files, images};
use crate::project::browser_storage::{BrowserStorage, Draft, fingerprint};
use crate::project::resources::ResourceKind;
use crate::project::{Project, ProjectError, new_project, save_project, templates};
use crate::resource_commands;
use crate::settings::MAX_RECENT;

/// The name of the sample project that a first visit opens.
pub const SAMPLE: &str = "hello";

/// How often Chassis looks for something to keep, or to open.
pub const TICK: Duration = Duration::from_millis(500);

/// How long changes may go without a download before Chassis offers one, and offers it again.
pub const REMIND_AFTER: Duration = Duration::from_secs(30 * 60);

/// How long nothing must have changed for the reminder to come up, so it doesn't interrupt typing.
pub const QUIET: Duration = Duration::from_secs(5);

/// How long to wait before asking the page again after it couldn't keep the projects.
const RETRY: Duration = Duration::from_secs(10);

/// How long the page may take to answer before the status bar stops saying [`KEPT`].
const SLOW: Duration = Duration::from_secs(5);

/// The status bar's text while the project is safe in the browser's storage.
pub const KEPT: &str = "Kept in this browser";

/// The status bar's text while the page is still copying the project.
pub const KEEPING: &str = "Not kept yet";

/// The status bar's text when the browser refuses to keep the project, or the project is outside the
/// folder it keeps.
pub const NOT_KEPT: &str = "Not kept: use Download Project";

/// The status bar's message when files are dropped and no project is open.
const NO_PROJECT: &str = "Open a project first: dropped files are added to it";

/// The reminder's text: an alert holds two short lines.
pub const REMINDER: &str = "The browser may clear its latest changes. Download a copy to keep.";

/// The reminder's buttons, left to right.
pub const REMINDER_BUTTONS: [&str; 2] = ["Download", "Later"];

/// Something only the page can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageRequest {
    /// Copy the home folder to the browser's storage, and answer in the mailbox.
    Keep,
    /// Let the person choose a zip, and leave it in the mailbox.
    Choose,
    /// Download the zip in the mailbox under this file name.
    Download(String),
}

/// What Chassis knows about keeping the projects.
#[derive(Debug, Clone, Default)]
pub struct KeepState {
    /// The storage; `None` until [`start`], which leaves everything here off.
    pub storage: Option<BrowserStorage>,
    /// The requests no page has taken: all of them on the desktop, none in a browser.
    pub requests: Vec<PageRequest>,
    /// The status bar's field about the open project; empty for none.
    pub label: &'static str,
    /// The draft last written.
    draft: Option<Draft>,
    /// The settings last written.
    settings: String,
    /// The fingerprint of what the page was last asked to keep.
    asked: Option<u64>,
    /// When the page was asked, while it hasn't answered.
    waiting: Option<SystemTime>,
    /// Whether the page's last answer was that the projects are kept.
    kept: bool,
    /// Not to ask the page again before this time.
    retry_at: Option<SystemTime>,
    /// The open project and its fingerprint, to notice its changes.
    project: Option<(PathBuf, u64)>,
    /// When the open project last changed.
    changed: Option<SystemTime>,
    /// Not to offer a download before this time.
    remind_at: Option<SystemTime>,
}

/// Starts keeping projects: lists the ones kept in **Open Recent**, brings back the unsaved edits
/// of the project that [`app::restore_session`] reopened, and starts the timer.
///
/// # Arguments
///
/// * `state` - The application state, with its session restored.
/// * `engine` - The engine.
/// * `storage` - Where the projects are.
pub fn start(state: &mut ChassisState, engine: &mut Engine<ChassisState>, storage: BrowserStorage) {
    for project in storage.projects() {
        if !state.settings.recent.contains(&project) && state.settings.recent.len() < MAX_RECENT {
            state.settings.recent.push(project);
        }
    }

    app::show_recent(engine.widgets(), state);

    if let Some(draft) = storage.read_draft()
        && !restore(state, engine, draft)
    {
        // Left over, it would come back over newer work.
        storage.remove_draft();
    }

    state.keep.storage = Some(storage);
    engine.on_timer(TICK, true, |state: &mut ChassisState, ui| {
        tick(state, ui, SystemTime::now());
    });
}

/// Opens the sample project [`SAMPLE`] for someone who has no project kept: the page is never
/// empty on a first visit.  It does nothing when a project is open or kept, so it never replaces
/// work, or before [`start`].  A sample that can't be made is explained in the status bar.
///
/// # Arguments
///
/// * `state` - The application state, after [`start`].
/// * `engine` - The engine.
pub fn open_sample(state: &mut ChassisState, engine: &mut Engine<ChassisState>) {
    let Some(storage) = &state.keep.storage else {
        return;
    };

    if state.project.is_some() || !storage.projects().is_empty() {
        return;
    }

    match sample(&storage.home().join(SAMPLE)) {
        Ok(project) => app::set_project(state, engine, project),
        Err(error) => {
            state.message = format!("The sample project could not be made: {error}");
            app::refresh_status(engine.widgets(), state);
        }
    }
}

/// Writes the sample project.
///
/// # Arguments
///
/// * `folder` - The project's folder, which is new or empty.
///
/// # Returns
///
/// The project.
///
/// # Errors
///
/// The errors of [`new_project`] and [`save_project`].
fn sample(folder: &Path) -> Result<Project, ProjectError> {
    let registry = app::registry();
    let mut project = new_project(folder, &registry)?;

    save_project(&mut project, templates::sample_resources(), &registry)?;
    Ok(project)
}

/// Brings back the unsaved edits of the open project, with the form and the tab they were made in.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `engine` - The engine.
/// * `draft` - The edits.
///
/// # Returns
///
/// `false` if they belong to a project that isn't open.
fn restore(state: &mut ChassisState, engine: &mut Engine<ChassisState>, draft: Draft) -> bool {
    if state.project.as_ref().map(|p| p.root()) != Some(draft.project.as_path()) {
        return false;
    }

    let remembered = state.settings.project(&draft.project).cloned();

    for edit in &draft.code {
        code_view::restore(state, edit);
    }

    state.inherited = Some(Snapshot::of(&draft.resources));
    resource_commands::install(state, engine, draft.resources.clone(), None);
    state.keep.draft = Some(draft);

    // A form added since the last save wasn't there yet when the project opened.
    if let Some(remembered) = remembered {
        if let Some(form) = remembered.form
            && state.editor.form() != Some(form.as_str())
            && state
                .resources
                .as_ref()
                .is_some_and(|f| f.form(&form).is_some())
        {
            app::open_resource(state, engine, ResourceKind::Forms, &form);
        }

        if state.editor.select(remembered.tab) {
            code_view::switched(state, engine);
        }
    }

    true
}

/// Keeps what changed, and takes what the page left.  The timer runs it every [`TICK`].
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `now` - The time.
pub fn tick(state: &mut ChassisState, ui: &mut Ui<ChassisState>, now: SystemTime) {
    let Some(storage) = state.keep.storage.clone() else {
        return;
    };

    match storage.take_answer() {
        Some(Ok(())) => (state.keep.kept, state.keep.waiting) = (true, None),
        Some(Err(_)) => {
            // The page shows the reason.
            (state.keep.kept, state.keep.waiting) = (false, None);
            state.keep.asked = None;
            state.keep.retry_at = Some(now + RETRY);
        }
        None => {}
    }

    let drafted = keep_draft(state, &storage);

    notice_changes(state, matches!(drafted, Ok(true)), now);
    keep_settings(state, ui);

    if state.keep.retry_at.is_none_or(|at| now >= at)
        && let Ok(print) = storage.fingerprint()
        && state.keep.asked != Some(print)
    {
        state.keep.retry_at = None;
        state.keep.asked = Some(print);
        state.keep.waiting.get_or_insert(now);
        ask(state, PageRequest::Keep);
    }

    show_label(state, ui, drafted.is_ok(), now);

    // A dialog that is open is finished first.
    if ui.widgets().top_modal().is_some() || state.confirming {
        return;
    }

    let dropped = storage.dropped();

    if let Some(zip) = storage.take_zip() {
        open_zip(state, ui, zip);
    } else if !dropped.is_empty() {
        add_files(state, ui, &dropped);
        storage.remove_dropped(&dropped);
    } else {
        remind(state, ui, now);
    }
}

/// Adds files dropped on the page to the open project: PNG pictures as images, the rest as files.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `paths` - The files.
fn add_files(state: &mut ChassisState, ui: &mut Ui<ChassisState>, paths: &[PathBuf]) {
    if state.resources.is_none() {
        state.message = NO_PROJECT.to_string();
        app::refresh_status(ui.widgets(), state);
        return;
    }

    let (pictures, others): (Vec<PathBuf>, Vec<PathBuf>) =
        paths.iter().cloned().partition(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        });

    let mut refused = String::new();

    if !others.is_empty() {
        files::import_paths(state, ui, &others);
        refused.clone_from(&state.message);
    }

    if !pictures.is_empty() {
        images::import_paths(state, ui, &pictures);

        // Adding the pictures clears the status bar.
        if state.message.is_empty() && !refused.is_empty() {
            state.message = refused;
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Writes the open project's unsaved edits as the draft, or removes the draft once there are none.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `storage` - Where the draft goes.
///
/// # Returns
///
/// `true` if the edits changed since the last draft.
///
/// # Errors
///
/// The storage's error if the draft can't be written; it is tried again next time.
fn keep_draft(state: &mut ChassisState, storage: &BrowserStorage) -> std::io::Result<bool> {
    let (true, Some(project), Some(resources)) =
        (state.status.modified, &state.project, &state.resources)
    else {
        if state.keep.draft.take().is_some() {
            storage.remove_draft();
        }

        return Ok(false);
    };
    let code = code_view::edits(&state.code);

    if state.keep.draft.as_ref().is_some_and(|draft| {
        draft.project == project.root() && draft.resources == *resources && draft.code == code
    }) {
        return Ok(false);
    }

    let draft = Draft {
        project: project.root().to_path_buf(),
        resources: resources.clone(),
        code,
    };

    storage.write_draft(&draft)?;
    state.keep.draft = Some(draft);
    Ok(true)
}

/// Notes since when the open project has changes that weren't downloaded.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `drafted` - Its unsaved edits changed.
/// * `now` - The time.
fn notice_changes(state: &mut ChassisState, drafted: bool, now: SystemTime) {
    let Some(project) = &state.project else {
        return;
    };
    let root = project.root().to_path_buf();
    let Ok(print) = fingerprint(project.storage().as_ref()) else {
        return;
    };
    let before = state.keep.project.replace((root.clone(), print));
    // A project just opened or downloaded has nothing to compare with.
    let written = before.is_some_and(|(path, old)| path == root && old != print);

    if drafted || written {
        state.keep.changed = Some(now);
        state.settings.note_change(&root, seconds(now));
    }
}

/// Writes the settings when they changed.  A page isn't closed as a window is, so what the desktop
/// remembers at the end is kept all along here.  The window's size is the page's, not kept.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn keep_settings(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    app::remember_session(state, ui.widgets());
    state.settings.window = None;

    let settings = state.settings.to_json();

    if settings != state.keep.settings && state.settings.save().is_ok() {
        state.keep.settings = settings;
    }
}

/// Says in the status bar whether the open project is kept.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `drafted` - Its unsaved edits could be written.
/// * `now` - The time.
fn show_label(state: &mut ChassisState, ui: &mut Ui<ChassisState>, drafted: bool, now: SystemTime) {
    let keep = &state.keep;
    let slow = keep
        .waiting
        .is_some_and(|since| now.duration_since(since).unwrap_or_default() >= SLOW);
    let outside = matches!(
        (&keep.storage, &state.project),
        (Some(storage), Some(project)) if !storage.holds(project.root())
    );
    let label = if state.project.is_none() {
        ""
    } else if outside || !drafted || keep.retry_at.is_some() {
        NOT_KEPT
    } else if keep.kept && !slow {
        KEPT
    } else {
        KEEPING
    };

    if state.keep.label != label {
        state.keep.label = label;
        app::refresh_status(ui.widgets(), state);
    }
}

/// Opens a project from a zip, in a folder of its own, after asking about unsaved changes.  A zip
/// that is refused is explained in an alert, and the open project stays.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `zip` - The zip's bytes.
fn open_zip(state: &mut ChassisState, ui: &mut Ui<ChassisState>, zip: Vec<u8>) {
    app::confirm_discard(state, ui, move |state, ui| {
        let Some(storage) = &state.keep.storage else {
            return;
        };

        match storage.import(&zip) {
            Ok(folder) => app::open_path(state, ui, &folder),
            Err(error) => app::show_error(state, ui, "The project could not be opened", &error),
        }
    });
}

/// Runs **Open** in the browser: the page asks for a zip from the computer.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn choose(state: &mut ChassisState) {
    ask(state, PageRequest::Choose);
}

/// Runs **Download Project**: saves the project if it has unsaved changes, and downloads it as a
/// zip.  A project that can't be saved isn't downloaded, and an alert says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn download(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if state.status.modified && !app::save(state, ui) {
        return;
    }

    let (Some(storage), Some(project)) = (&state.keep.storage, &state.project) else {
        return;
    };
    let root = project.root().to_path_buf();

    match storage.pack(project) {
        Ok(name) => {
            state.message = format!("Downloaded {name}: unpack it, then cargo run");
            state.settings.note_download(&root);
            // Saving just now isn't a change since the download.
            state.keep.project = None;
            state.keep.remind_at = None;
            app::refresh_status(ui.widgets(), state);
            ask(state, PageRequest::Download(name));
        }
        Err(error) => app::show_error(state, ui, "The project could not be downloaded", &error),
    }
}

/// Offers a download once the open project's changes have gone [`REMIND_AFTER`] without one, and
/// nothing changed for [`QUIET`].
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `now` - The time.
fn remind(state: &mut ChassisState, ui: &mut Ui<ChassisState>, now: SystemTime) {
    let Some(root) = state.project.as_ref().map(|p| p.root().to_path_buf()) else {
        return;
    };
    let since = |time: SystemTime| now.duration_since(time).unwrap_or_default();
    let due = state
        .settings
        .changed_since_download(&root)
        .is_some_and(|at| since(UNIX_EPOCH + Duration::from_secs(at)) >= REMIND_AFTER)
        && state.keep.remind_at.is_none_or(|at| now >= at)
        && state.keep.changed.is_none_or(|at| since(at) >= QUIET);

    if !due {
        return;
    }

    state.keep.remind_at = Some(now + REMIND_AFTER);

    let alert = ui.alert(
        AlertKind::Warning,
        &format!("Download {}?", project_name(&root)),
        REMINDER,
        &REMINDER_BUTTONS,
        0,
        |state: &mut ChassisState, ui, choice| {
            if choice == 0 {
                download(state, ui);
            }
        },
    );

    app::float(ui, alert.id());
}

/// Returns the name a kept project is shown by.
///
/// # Arguments
///
/// * `root` - The project's folder.
///
/// # Returns
///
/// Its path below [`HOME`](super::HOME), such as `hello`; the whole path for a folder elsewhere.
pub fn project_name(root: &Path) -> String {
    root.strip_prefix(super::HOME)
        .unwrap_or(root)
        .to_string_lossy()
        .into_owned()
}

/// Returns a time as the settings store it.
///
/// # Arguments
///
/// * `time` - The time.
///
/// # Returns
///
/// The seconds since 1 January 1970.
fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Asks the page to do something.
///
/// # Arguments
///
/// * `_state` - The application state; not used, as the page answers in the mailbox.
/// * `request` - What to do.
#[cfg(target_os = "emscripten")]
fn ask(_state: &mut ChassisState, request: PageRequest) {
    unsafe extern "C" {
        /// Runs a script in the page.
        fn emscripten_run_script(script: *const std::ffi::c_char);
    }

    let script = match request {
        PageRequest::Keep => "chassisPage.keep()".to_string(),
        PageRequest::Choose => "chassisPage.choose()".to_string(),
        // As JSON, the name is a string literal whatever is in it.
        PageRequest::Download(name) => {
            format!("chassisPage.download({})", serde_json::Value::from(name))
        }
    };

    if let Ok(script) = std::ffi::CString::new(script) {
        // SAFETY: `script` is a NUL-terminated string that outlives the call.
        unsafe { emscripten_run_script(script.as_ptr()) };
    }
}

/// Leaves a request in [`KeepState::requests`], as there is no page.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `request` - What to do.
#[cfg(not(target_os = "emscripten"))]
fn ask(state: &mut ChassisState, request: PageRequest) {
    state.keep.requests.push(request);
}
