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

//! # Workspace settings
//!
//! Chassis remembers how the person left it, so that restarting brings the same workspace back:
//!
//! * the **window's size**;
//! * each **pane's size** and whether it is **collapsed** (the project drawer, Project, Palette,
//!   the inspector, and the output panel);
//! * the **last project**, which Chassis reopens at start;
//! * the **recent projects**, listed in **File ▸ Open Recent**, newest first;
//! * for each project, the **form that was open** and the **active tab** (Designer or Code),
//!   and the assistant's activity log, when the person keeps it with the workspace;
//! * the Code tab's **editor theme**, chosen in **View ▸ Editor Theme**
//!   ([`theme_menu`](crate::code::theme_menu));
//! * the **assistant settings**: whether AI assistants may connect, and where, with their token,
//!   and what they may do ([`assistant::settings`](crate::assistant::settings));
//! * the **debugging settings**: the preferred IDE, which IDEs get debug configurations, and VS
//!   Code's debugger ([`debug`](crate::debug));
//! * for each project, its **event breakpoints**
//!   ([`event_breakpoints`](crate::debug::event_breakpoints));
//! * the **hot reload settings**: when a change goes to the running application, and whether a
//!   change that needs it rebuilds the application at once, and whether a rebuild returns to
//!   the same form (fast restart)
//!   ([`hot_reload`](crate::live::hot_reload)).
//!
//! They live in a JSON file, `settings.json`, in the user's configuration directory
//! ([`config_dir`]), never in the project:
//!
//! | System | Folder |
//! |---|---|
//! | macOS | `~/Library/Application Support/chassis` |
//! | Windows | `%APPDATA%\chassis` |
//! | Linux and others | `$XDG_CONFIG_HOME/chassis`, or `~/.config/chassis` |
//!
//! Setting `CHASSIS_CONFIG_DIR` uses that folder instead.  A missing, unreadable, or damaged file
//! gives the defaults; saving never stops Chassis from closing.  The window's position is not
//! saved: Pushrod's backend opens windows centered.
//!
//! ```mermaid
//! flowchart LR
//!     start[Chassis starts] --> load[Settings::load]
//!     load --> size[Window opens at the saved size]
//!     load --> panes[restore_layout]
//!     load --> last[Reopen the last project]
//!     last --> form[Restore its form and tab]
//!     open[A project opens] --> recent[Recent projects, File menu]
//!     quit[Quit or close] --> capture[capture_layout]
//!     capture --> save[Settings::save]
//! ```

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::split_view::SplitView;
use serde_json::{Map, Value, json};

use crate::assistant::AssistantSettings;
use crate::assistant::activity::SavedTurn;
use crate::debug::DebugSettings;
use crate::editor_tabs::EditorTab;
use crate::live::hot_reload::HotReloadSettings;
use crate::project::storage::{FolderStorage, ProjectStorage};
use crate::web;
use crate::workspace::{self, WorkspaceIds};

/// The name of the settings file.
pub const FILE_NAME: &str = "settings.json";

/// The environment variable that names the settings folder, instead of the system's.
pub const CONFIG_DIR_VAR: &str = "CHASSIS_CONFIG_DIR";

/// How many recent projects are kept, and so how many entries **Open Recent** has: more in a
/// browser, where it is the only way to a project kept there.
pub const MAX_RECENT: usize = if web::BROWSER { 24 } else { 8 };

/// How many projects keep their open form and active tab.
pub const MAX_PROJECTS: usize = 32;

/// The text of **Open Recent**'s only entry while there are no recent projects.
pub const NO_RECENT: &str = "(none)";

/// The title of the **File** menu's submenu that lists the recent projects.
pub const RECENT_TITLE: &str = "Open Recent";

/// The saved size of one pane of the workspace.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneState {
    /// The pane's size along its split, in pixels; `None` to keep the opening size.
    pub size: Option<u32>,
    /// The pane is collapsed.
    pub collapsed: bool,
}

/// Where the workspace's dividers are, and which panes are collapsed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneLayout {
    /// The project drawer's width.
    pub drawer: PaneState,
    /// The inspector's width.
    pub inspector: PaneState,
    /// The Project section's height.
    pub project: PaneState,
    /// The Palette section.
    pub palette: PaneState,
    /// The output panel's height.
    pub output: PaneState,
}

/// What Chassis remembers about one project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectSettings {
    /// The form that was open; `None` for the first one.
    pub form: Option<String>,
    /// The active tab.
    pub tab: EditorTab,
    /// The assistant's activity log, when the person keeps it with the workspace; empty
    /// otherwise.
    pub log: Vec<SavedTurn>,
}

/// Everything Chassis remembers between sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The file the settings are saved to; `None` never saves (the default, as in tests).
    pub path: Option<PathBuf>,
    /// The window's size when Chassis last closed.
    pub window: Option<(u32, u32)>,
    /// The panes when Chassis last closed; `None` keeps the opening layout.
    pub layout: Option<PaneLayout>,
    /// The project that was open when Chassis last closed or the last one opened.
    pub last_project: Option<PathBuf>,
    /// The recent projects, newest first, at most [`MAX_RECENT`].
    pub recent: Vec<PathBuf>,
    /// The projects' settings, newest first, at most [`MAX_PROJECTS`].
    pub projects: Vec<(PathBuf, ProjectSettings)>,
    /// The [id](chassis_code_editor::EditorTheme::id) of the Code tab's editor theme; `None` for
    /// the default, Light. An id no built-in theme has is kept, and Light is drawn.
    pub editor_theme: Option<String>,
    /// Whether AI assistants may connect, where Chassis listens for them, and their token.
    pub assistant: AssistantSettings,
    /// How Chassis sets up the developer's IDE for debugging, chosen in **Run ▸ Debug
    /// Settings…** ([`debug`](crate::debug)).
    pub debugging: DebugSettings,
    /// When a change goes to the running application, and whether a change that needs a
    /// rebuild rebuilds it at once, chosen in **Run ▸ Debug Settings…**
    /// ([`hot_reload`](crate::live::hot_reload)).
    pub hot_reload: HotReloadSettings,
    /// Each project's event breakpoints: the names of the handlers the debugger stops in.
    /// Newest first, at most [`MAX_PROJECTS`].
    pub event_breakpoints: Vec<(PathBuf, BTreeSet<String>)>,
    /// The projects with changes that weren't downloaded, each with the time of the first, in
    /// seconds since 1 January 1970.  Only Chassis in a browser notes them
    /// ([`projects`](crate::web::projects)).
    pub undownloaded: Vec<(PathBuf, u64)>,
}

/// Returns the folder the settings file lives in.
///
/// # Returns
///
/// The folder named by `CHASSIS_CONFIG_DIR`, else the system's configuration folder for
/// Chassis (see the module's table); `None` if the home folder is unknown.
pub fn config_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };

    if let Some(dir) = var(CONFIG_DIR_VAR) {
        return Some(dir);
    }

    if cfg!(windows) {
        return var("APPDATA").map(|dir| dir.join("chassis"));
    }

    if cfg!(target_os = "macos") {
        return var("HOME").map(|dir| dir.join("Library/Application Support/chassis"));
    }

    var("XDG_CONFIG_HOME")
        .or_else(|| var("HOME").map(|dir| dir.join(".config")))
        .map(|dir| dir.join("chassis"))
}

/// Returns the pane's saved state as JSON.
fn pane_json(pane: &PaneState) -> Value {
    json!({ "size": pane.size, "collapsed": pane.collapsed })
}

/// Reads a pane's saved state; anything missing or of the wrong type gives the default.
fn pane_from(value: Option<&Value>) -> PaneState {
    PaneState {
        size: value
            .and_then(|v| v.get("size"))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        collapsed: value
            .and_then(|v| v.get("collapsed"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

/// Writes an assistant's activity log as JSON: each turn's request, and its calls as a tool and
/// its main arguments.
///
/// # Arguments
///
/// * `log` - The turns.
///
/// # Returns
///
/// The JSON array.
fn log_json(log: &[SavedTurn]) -> Value {
    log.iter()
        .map(|turn| json!({ "request": turn.request, "calls": turn.calls }))
        .collect()
}

/// Reads an assistant's activity log.
///
/// # Arguments
///
/// * `value` - The JSON array, as [`log_json`] writes it.
///
/// # Returns
///
/// The turns; what is damaged is left out.
fn log_from(value: &Value) -> Vec<SavedTurn> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|turn| {
            Some(SavedTurn {
                request: turn.get("request")?.as_str()?.to_string(),
                calls: serde_json::from_value(turn.get("calls")?.clone()).ok()?,
            })
        })
        .collect()
}

/// Reads a string as a path.
fn path_from(value: &Value) -> Option<PathBuf> {
    value.as_str().filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Splits a settings file's path into a storage for its folder and its name.
///
/// # Arguments
///
/// * `path` - The settings file.
///
/// # Returns
///
/// The folder's storage, and the file's name in it.
fn storage_of(path: &Path) -> (FolderStorage, PathBuf) {
    let folder = path.parent().unwrap_or(Path::new(""));
    let name = path.file_name().map(PathBuf::from).unwrap_or_default();

    (FolderStorage::new(folder), name)
}

/// Writes a file that only its owner may read or write (`0600`), through a temporary file
/// created with those permissions and then moved into place, so neither the temporary file nor
/// the result is ever readable by other users.  Creates the file's folder.
///
/// # Arguments
///
/// * `path` - The file.
/// * `bytes` - Its new contents.
///
/// # Returns
///
/// The error if the file could not be written.
#[cfg(unix)]
fn write_owner_only(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        // storage-check: allow (the settings live in the user's configuration folder, not a project)
        std::fs::create_dir_all(parent)?;
    }

    let temporary = path.with_extension("json.tmp");

    // A temporary file left by a crash may have wider permissions; `create_new` never reuses it.
    // storage-check: allow (the settings live in the user's configuration folder, not a project)
    match std::fs::remove_file(&temporary) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }

    // storage-check: allow (the settings live in the user's configuration folder, not a project)
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;

    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);

    // storage-check: allow (the settings live in the user's configuration folder, not a project)
    std::fs::rename(&temporary, path)
}

impl Settings {
    /// Reads the settings from the user's configuration folder, and remembers where, so
    /// [`Settings::save`] writes them back there.
    ///
    /// # Returns
    ///
    /// The settings; the defaults if the file is missing or damaged.
    pub fn load() -> Settings {
        match config_dir() {
            Some(dir) => Settings::load_from(dir.join(FILE_NAME)),
            None => Settings::default(),
        }
    }

    /// Reads the settings from a file, and remembers it as the one to save to.
    ///
    /// # Arguments
    ///
    /// * `path` - The settings file.
    ///
    /// # Returns
    ///
    /// The settings; the defaults if the file is missing or damaged.
    pub fn load_from(path: PathBuf) -> Settings {
        let (storage, name) = storage_of(&path);
        let mut settings = Settings::read_from(&storage, &name);

        settings.path = Some(path);
        settings
    }

    /// Reads the settings from a file in any storage, such as the browser's.
    ///
    /// # Arguments
    ///
    /// * `storage` - Where the file is.
    /// * `rel` - The settings file, relative to the storage.
    ///
    /// # Returns
    ///
    /// The settings, with no [`path`](Settings::path); the defaults if the file is missing or
    /// damaged.
    pub fn read_from(storage: &dyn ProjectStorage, rel: &Path) -> Settings {
        storage
            .read_to_string(rel)
            .ok()
            .and_then(|text| Settings::from_json(&text))
            .unwrap_or_default()
    }

    /// Parses settings from JSON text.
    ///
    /// # Arguments
    ///
    /// * `text` - The file's text.
    ///
    /// # Returns
    ///
    /// The settings; `None` if `text` is not a JSON object.  A field of the wrong type is left
    /// at its default.
    pub fn from_json(text: &str) -> Option<Settings> {
        let root: Value = serde_json::from_str(text).ok()?;
        let root = root.as_object()?;
        let window = root.get("window").and_then(|w| {
            let side = |name: &str| {
                w.get(name)
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
            };

            Some((side("width")?, side("height")?)).filter(|&(w, h)| w > 0 && h > 0)
        });
        let layout = root.get("layout").map(|l| PaneLayout {
            drawer: pane_from(l.get("drawer")),
            inspector: pane_from(l.get("inspector")),
            project: pane_from(l.get("project")),
            palette: pane_from(l.get("palette")),
            output: pane_from(l.get("output")),
        });
        let mut recent: Vec<PathBuf> = Vec::new();

        for path in root
            .get("recent")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(path_from)
        {
            if !recent.contains(&path) && recent.len() < MAX_RECENT {
                recent.push(path);
            }
        }

        let projects = root
            .get("projects")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let path = entry.get("path").and_then(path_from)?;
                let form = entry
                    .get("form")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let tab = match entry.get("tab").and_then(Value::as_str) {
                    Some("code") => EditorTab::Code,
                    _ => EditorTab::Designer,
                };

                let log = entry.get("log").map(log_from).unwrap_or_default();

                Some((path, ProjectSettings { form, tab, log }))
            })
            .take(MAX_PROJECTS)
            .collect();

        Some(Settings {
            path: None,
            window,
            layout,
            last_project: root.get("last_project").and_then(path_from),
            recent,
            projects,
            editor_theme: root
                .get("editor_theme")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_string),
            assistant: AssistantSettings::from_json(root.get("assistant")),
            debugging: DebugSettings::from_json(root.get("debugging")),
            hot_reload: HotReloadSettings::from_json(root.get("hot_reload")),
            event_breakpoints: root
                .get("event_breakpoints")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|entry| {
                    let path = entry.get("path").and_then(path_from)?;
                    let handlers = entry
                        .get("handlers")?
                        .as_array()?
                        .iter()
                        .filter_map(|name| name.as_str().map(str::to_string))
                        .collect();

                    Some((path, handlers))
                })
                .take(MAX_PROJECTS)
                .collect(),
            undownloaded: root
                .get("undownloaded")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|entry| {
                    let path = entry.get("path").and_then(path_from)?;

                    Some((path, entry.get("since").and_then(Value::as_u64)?))
                })
                .collect(),
        })
    }

    /// Writes the settings as JSON text.
    ///
    /// # Returns
    ///
    /// The file's text.
    pub fn to_json(&self) -> String {
        let mut root = Map::new();

        if let Some((width, height)) = self.window {
            root.insert("window".into(), json!({ "width": width, "height": height }));
        }

        if let Some(layout) = &self.layout {
            root.insert(
                "layout".into(),
                json!({
                    "drawer": pane_json(&layout.drawer),
                    "inspector": pane_json(&layout.inspector),
                    "project": pane_json(&layout.project),
                    "palette": pane_json(&layout.palette),
                    "output": pane_json(&layout.output),
                }),
            );
        }

        if let Some(last) = &self.last_project {
            root.insert("last_project".into(), json!(last.to_string_lossy()));
        }

        let recent: Vec<_> = self
            .recent
            .iter()
            .map(|path| json!(path.to_string_lossy()))
            .collect();
        let projects: Vec<_> = self
            .projects
            .iter()
            .map(|(path, project)| {
                let mut entry = json!({
                    "path": path.to_string_lossy(),
                    "form": project.form,
                    "tab": if project.tab == EditorTab::Code { "code" } else { "designer" },
                });

                if !project.log.is_empty() {
                    entry["log"] = log_json(&project.log);
                }

                entry
            })
            .collect();

        root.insert("recent".into(), Value::Array(recent));
        root.insert("projects".into(), Value::Array(projects));

        if let Some(theme) = &self.editor_theme {
            root.insert("editor_theme".into(), json!(theme));
        }

        root.insert("assistant".into(), self.assistant.to_json());

        if self.debugging != DebugSettings::default() {
            root.insert("debugging".into(), self.debugging.to_json());
        }

        if self.hot_reload != HotReloadSettings::default() {
            root.insert("hot_reload".into(), self.hot_reload.to_json());
        }

        if !self.event_breakpoints.is_empty() {
            let breakpoints = self
                .event_breakpoints
                .iter()
                .map(|(path, handlers)| {
                    json!({ "path": path.to_string_lossy(), "handlers": handlers })
                })
                .collect();

            root.insert("event_breakpoints".into(), Value::Array(breakpoints));
        }

        if !self.undownloaded.is_empty() {
            let undownloaded = self
                .undownloaded
                .iter()
                .map(|(path, since)| json!({ "path": path.to_string_lossy(), "since": since }))
                .collect();

            root.insert("undownloaded".into(), Value::Array(undownloaded));
        }

        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default()
    }

    /// Writes the settings to their file, creating its folder.  Does nothing without a
    /// [`path`](Settings::path).
    ///
    /// The file holds the assistant's bearer token, so on Unix it is written readable and
    /// writable by its owner only (`0600`), even when it already existed with wider
    /// permissions.  Like [`Settings::write_to`], it is written to a temporary file first and
    /// then moved into place.
    ///
    /// # Returns
    ///
    /// The error if the file could not be written.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };

        #[cfg(unix)]
        {
            write_owner_only(path, self.to_json().as_bytes())
        }

        #[cfg(not(unix))]
        {
            let (storage, name) = storage_of(path);

            self.write_to(&storage, &name)
        }
    }

    /// Writes the settings to a file in any storage, such as the browser's.  They are written to
    /// a temporary file first and then moved into place, so a crash never leaves half a file.
    ///
    /// # Arguments
    ///
    /// * `storage` - Where the file goes.
    /// * `rel` - The settings file, relative to the storage.
    ///
    /// # Returns
    ///
    /// The error if the file could not be written.
    pub fn write_to(&self, storage: &dyn ProjectStorage, rel: &Path) -> std::io::Result<()> {
        let temporary = rel.with_extension("json.tmp");

        storage.write(&temporary, self.to_json().as_bytes())?;
        storage.rename(&temporary, rel)
    }

    /// Records that a project was opened: it becomes the last project and the newest recent
    /// one.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    pub fn opened(&mut self, root: &Path) {
        self.recent.retain(|path| path != root);
        self.recent.insert(0, root.to_path_buf());
        self.recent.truncate(MAX_RECENT);
        self.last_project = Some(root.to_path_buf());
    }

    /// Forgets a project that can no longer be opened, so it is neither listed nor reopened.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    pub fn forget(&mut self, root: &Path) {
        self.recent.retain(|path| path != root);
        self.projects.retain(|(path, _)| path != root);
        self.event_breakpoints.retain(|(path, _)| path != root);
        self.note_download(root);

        if self.last_project.as_deref() == Some(root) {
            self.last_project = None;
        }
    }

    /// Notes that a project changed, unless it already has changes that weren't downloaded.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    /// * `now` - The time, in seconds since 1 January 1970.
    pub fn note_change(&mut self, root: &Path, now: u64) {
        if self.changed_since_download(root).is_none() {
            self.undownloaded.push((root.to_path_buf(), now));
        }
    }

    /// Notes that a project was downloaded as it is.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    pub fn note_download(&mut self, root: &Path) {
        self.undownloaded.retain(|(path, _)| path != root);
    }

    /// Returns since when a project has changes that weren't downloaded.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    ///
    /// # Returns
    ///
    /// The time, in seconds since 1 January 1970; `None` if there are none.
    pub fn changed_since_download(&self, root: &Path) -> Option<u64> {
        self.undownloaded
            .iter()
            .find(|(path, _)| path == root)
            .map(|&(_, since)| since)
    }

    /// Returns a project's event breakpoints.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    ///
    /// # Returns
    ///
    /// The handlers' names; `None` if it has none.
    pub fn breakpoints(&self, root: &Path) -> Option<&BTreeSet<String>> {
        self.event_breakpoints
            .iter()
            .find(|(path, _)| path == root)
            .map(|(_, handlers)| handlers)
    }

    /// Remembers a project's event breakpoints, making them the newest.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    /// * `handlers` - The handlers' names; none forgets the project's.
    pub fn set_breakpoints(&mut self, root: &Path, handlers: BTreeSet<String>) {
        self.event_breakpoints.retain(|(path, _)| path != root);

        if !handlers.is_empty() {
            self.event_breakpoints
                .insert(0, (root.to_path_buf(), handlers));
            self.event_breakpoints.truncate(MAX_PROJECTS);
        }
    }

    /// Returns what is remembered about a project.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    ///
    /// # Returns
    ///
    /// Its settings, or `None` if there are none.
    pub fn project(&self, root: &Path) -> Option<&ProjectSettings> {
        self.projects
            .iter()
            .find(|(path, _)| path == root)
            .map(|(_, project)| project)
    }

    /// Remembers a project's open form and active tab, making it the newest.
    ///
    /// # Arguments
    ///
    /// * `root` - The project's folder.
    /// * `project` - What to remember.
    pub fn set_project(&mut self, root: &Path, project: ProjectSettings) {
        self.projects.retain(|(path, _)| path != root);
        self.projects.insert(0, (root.to_path_buf(), project));
        self.projects.truncate(MAX_PROJECTS);
    }
}

/// The smallest window size restored; a saved size below it is ignored.
pub const MIN_WINDOW: (u32, u32) = (640, 400);

/// Returns the size the window opens at.
///
/// # Arguments
///
/// * `settings` - The saved settings.
///
/// # Returns
///
/// The saved size, or the default size ([`crate::app::window_size`]) if none was saved or it is
/// smaller than [`MIN_WINDOW`].
pub fn opening_size(settings: &Settings) -> pushrod::geometry::Size {
    match settings.window {
        Some((w, h)) if w >= MIN_WINDOW.0 && h >= MIN_WINDOW.1 => pushrod::geometry::size(w, h),
        _ => crate::app::window_size(),
    }
}

/// Reads the window's size.
///
/// # Arguments
///
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The root widget's size, which follows the window; `None` if there is no root.
pub fn window_size(cache: &WidgetCache) -> Option<(u32, u32)> {
    cache.get(ROOT_WIDGET_ID).map(|root| {
        let size = root.get_size();

        (size.w, size.h)
    })
}

/// Reads a pane's state from its split view.
fn read_pane(cache: &WidgetCache, split: WidgetId, pane: usize) -> PaneState {
    let Some(split) = cache.get_as::<SplitView>(split) else {
        return PaneState::default();
    };
    let collapsed = split.is_collapsed(pane);

    PaneState {
        size: split.sizes().get(pane).copied().filter(|_| !collapsed),
        collapsed,
    }
}

/// Reads where the workspace's dividers are and which panes are collapsed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
///
/// # Returns
///
/// The layout.
pub fn capture_layout(cache: &WidgetCache, ids: &WorkspaceIds) -> PaneLayout {
    PaneLayout {
        drawer: read_pane(cache, ids.split, workspace::DRAWER),
        inspector: read_pane(cache, ids.split, workspace::INSPECTOR),
        project: read_pane(cache, ids.drawer, 0),
        palette: read_pane(cache, ids.drawer, 1),
        output: read_pane(cache, ids.editor_split, workspace::OUTPUT),
    }
}

/// Collapses or restores a pane to match the saved state.
fn set_collapsed(cache: &mut WidgetCache, split: WidgetId, pane: usize, collapsed: bool) {
    let Some(view) = cache.get_as_mut::<SplitView>(split) else {
        return;
    };

    if view.is_collapsed(pane) == collapsed {
        return;
    }

    if pane == 0 {
        // A divider collapses the smaller pane next to it, the first when they are equal.
        if !collapsed || {
            let sizes = view.sizes();

            sizes[0] <= sizes[1]
        } {
            view.toggle_collapse(0);
        } else {
            let sizes = view.sizes();
            let at = view.positions()[0];

            view.set_position(0, at - ((sizes[0] - sizes[1]) / 2 + 1) as i32);
            view.toggle_collapse(0);
        }
    } else {
        workspace::toggle_pane_after(cache, split, pane - 1);
    }
}

/// Moves a divider so that the pane before it, or the last pane, has the saved size.
fn set_size(cache: &mut WidgetCache, split: WidgetId, pane: usize, size: u32, last: bool) {
    let Some(view) = cache.get_as_mut::<SplitView>(split) else {
        return;
    };

    if view.is_collapsed(pane) {
        return;
    }

    if last {
        let divider = pane - 1;
        let now = view.sizes()[pane];
        let at = view.positions()[divider];

        view.set_position(divider, at + now as i32 - size as i32);
    } else {
        view.set_position(pane, size as i32);
    }
}

/// Puts the workspace's dividers and collapsed panes where they were saved.  Panes the layout
/// has no size for keep theirs.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The workspace's widgets.
/// * `layout` - The saved layout.
pub fn restore_layout(cache: &mut WidgetCache, ids: &WorkspaceIds, layout: &PaneLayout) {
    let panes = [
        (ids.split, workspace::DRAWER, layout.drawer, false),
        (ids.split, workspace::INSPECTOR, layout.inspector, true),
        (ids.drawer, 0, layout.project, false),
        // Palette takes what Project leaves, so only its collapsed state is applied.
        (
            ids.drawer,
            1,
            PaneState {
                size: None,
                ..layout.palette
            },
            true,
        ),
        (ids.editor_split, workspace::OUTPUT, layout.output, true),
    ];

    // Open what was open first, so every size can be set; collapse afterwards.
    for &(split, pane, state, _) in &panes {
        if !state.collapsed {
            set_collapsed(cache, split, pane, false);
        }
    }

    for &(split, pane, state, last) in &panes {
        if let Some(size) = state.size {
            set_size(cache, split, pane, size, last);
        }
    }

    for &(split, pane, state, _) in &panes {
        if state.collapsed {
            set_collapsed(cache, split, pane, true);
        }
    }
}

/// Fills **Open Recent**'s entries with the recent projects, and disables the ones left over.
/// With no recent project, the first entry reads [`NO_RECENT`].  In a browser, where every
/// project is in one folder, an entry is the project's name.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `items` - The entries of the submenu, first to last.
/// * `recent` - The recent projects, newest first.
pub fn show_recent(cache: &mut WidgetCache, items: &[WidgetId], recent: &[PathBuf]) {
    for (slot, &id) in items.iter().enumerate() {
        let path = recent.get(slot);
        let text = match path {
            Some(path) if web::BROWSER => web::projects::project_name(path),
            Some(path) => path.to_string_lossy().into_owned(),
            None if slot == 0 => NO_RECENT.to_string(),
            None => String::new(),
        };

        if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
            item.set_text(text);
            item.set_enabled(path.is_some());
            item.set_hidden(path.is_none() && slot > 0);
        }
    }
}

/// Returns the **Open Recent** entry for the **File** menu: an item with a submenu of
/// [`MAX_RECENT`] entries, which [`show_recent`] fills.
///
/// # Returns
///
/// The menu item.
pub fn recent_item() -> MenuItem {
    let mut submenu = Menu::new(RECENT_TITLE);

    for _ in 0..MAX_RECENT {
        submenu = submenu.item(MenuItem::new(""));
    }

    MenuItem::new(RECENT_TITLE).submenu(submenu)
}

/// Returns the entries of the submenu of an item made by [`recent_item`].
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Open Recent** item, once it is in the menu.
///
/// # Returns
///
/// The IDs of the submenu's entries, first to last; empty if `item` has no submenu.
pub fn recent_entries(cache: &WidgetCache, item: WidgetId) -> Vec<WidgetId> {
    cache
        .get_as::<MenuItem>(item)
        .and_then(MenuItem::submenu_id)
        .and_then(|id| cache.get_as::<Menu>(id).map(Menu::items))
        .unwrap_or_default()
}
