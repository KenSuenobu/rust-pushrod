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

//! # Windows and dialogs
//!
//! A form is either a **window**, an operating-system window of its own with its own engine
//! (Pushrod's [`Application`](https://docs.rs/pushrod-sdl2/latest/pushrod_sdl2/struct.Application.html)),
//! or a **dialog**, shown inside a window.  The project settings in `Cargo.toml` say which forms
//! are windows and which one opens first:
//!
//! ```toml
//! [package.metadata.chassis]
//! resources = "demo.prsc"
//! windows = ["MainWindow", "Palette"]
//! startup = "MainWindow"
//! ```
//!
//! | Setting | Meaning | Without it |
//! |---|---|---|
//! | `windows` | the forms that open as separate windows; every other form is a dialog | the first form is the only window |
//! | `startup` | the window that opens when the application starts | the first form named in `windows` |
//!
//! When `windows` is set, code generation also writes `src/generated/windows.rs`
//! ([`WINDOWS_FILE`], from [`windows_source`]).  It holds an `App` that opens a window by its form
//! ID, and an `open_window` function for handlers:
//!
//! ```text
//! let mut app = generated::windows::App::new(AppState::default())?;
//!
//! app.open_window(generated::windows::STARTUP)?;
//! app.open_window(generated::ids::forms::PALETTE)?;
//! app.run();
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     manifest[Cargo.toml windows and startup] --> plan[Project::window_plan]
//!     plan --> source[windows_source]
//!     source --> file[src/generated/windows.rs]
//!     file --> app[App::open_window by form ID]
//!     app --> engine[a new engine per window]
//! ```

use std::path::{Path, PathBuf};

use pushrod::form::FormFile;
use pushrod::form::codegen::constant_name;

use super::{GENERATED_DIR, Project, ProjectError, form_module};

/// The generated file that opens the project's windows, relative to the project.
pub const WINDOWS_FILE: &str = "src/generated/windows.rs";

/// How a form is shown when the application runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormRole {
    /// A separate operating-system window, with its own engine.
    Window,
    /// A dialog, shown inside a window.
    Dialog,
}

/// Which forms are windows and which one opens first, checked against the resource file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowPlan {
    /// The forms that open as separate windows, in the order the settings list them.
    pub windows: Vec<String>,
    /// The window that opens when the application starts; `None` when the project has no forms.
    pub startup: Option<String>,
    /// Whether `Cargo.toml` sets `windows`.  Only then is [`WINDOWS_FILE`] generated.
    pub configured: bool,
}

impl WindowPlan {
    /// Says how a form is shown.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's name.
    ///
    /// # Returns
    ///
    /// [`FormRole::Window`] if the form is one of [`WindowPlan::windows`], otherwise
    /// [`FormRole::Dialog`].
    pub fn role(&self, form: &str) -> FormRole {
        if self.windows.iter().any(|w| w == form) {
            FormRole::Window
        } else {
            FormRole::Dialog
        }
    }
}

/// Builds the error for a bad window setting.
///
/// # Arguments
///
/// * `message` - What is wrong.
///
/// # Returns
///
/// A [`ProjectError::Manifest`].
fn bad_setting(message: String) -> ProjectError {
    ProjectError::Manifest { message }
}

impl Project {
    /// Works out which forms are windows and which one opens first, from the `windows` and
    /// `startup` settings of `[package.metadata.chassis]` (see [`windows`](super::windows)).
    ///
    /// The settings are checked here, not when the project loads, so a form renamed in the
    /// designer never stops the project from opening.
    ///
    /// # Returns
    ///
    /// The plan.  Without a `windows` setting, the first form is the only window and opens first.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if `windows` is empty, names a form twice or a form the
    /// resource file does not have, or if `startup` is not one of the windows.
    pub fn window_plan(&self) -> Result<WindowPlan, ProjectError> {
        let package = self.package();
        let forms = self.forms();
        let Some(windows) = &package.windows else {
            if let Some(startup) = &package.startup {
                return Err(bad_setting(format!(
                    "startup `{startup}` needs a windows list in [package.metadata.chassis]"
                )));
            }

            let first = forms.first().map(|f| f.name.clone());

            return Ok(WindowPlan {
                windows: first.iter().cloned().collect(),
                startup: first,
                configured: false,
            });
        };

        if windows.is_empty() {
            return Err(bad_setting(
                "windows must name at least one form".to_string(),
            ));
        }

        for (index, window) in windows.iter().enumerate() {
            if !forms.iter().any(|f| &f.name == window) {
                return Err(bad_setting(format!(
                    "windows names `{window}`, which is not a form of the resource file"
                )));
            }

            if windows[..index].contains(window) {
                return Err(bad_setting(format!("windows names `{window}` twice")));
            }
        }

        let startup = match &package.startup {
            Some(startup) if !windows.contains(startup) => {
                return Err(bad_setting(format!(
                    "startup `{startup}` is not one of the windows"
                )));
            }
            Some(startup) => startup.clone(),
            None => windows[0].clone(),
        };

        Ok(WindowPlan {
            windows: windows.clone(),
            startup: Some(startup),
            configured: true,
        })
    }
}

/// Returns the project-relative path of the generated windows file.
///
/// # Returns
///
/// [`WINDOWS_FILE`] as a path.
pub fn windows_path() -> PathBuf {
    PathBuf::from(WINDOWS_FILE)
}

/// Returns the resource file's path as `include_bytes!` sees it from `src/generated/`.
///
/// # Arguments
///
/// * `project` - The project.
///
/// # Returns
///
/// `../../<resource file>`, with forward slashes.
pub(crate) fn include_path(project: &Project) -> String {
    let rel = project
        .resource_path()
        .and_then(|p| p.strip_prefix(project.root()).ok())
        .unwrap_or_else(|| Path::new(""));
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();

    format!("../../{}", parts.join("/"))
}

/// Names a form's constant in the generated `ids::forms` module.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The constant's name, such as `MAIN_WINDOW` for `MainWindow`.
///
/// # Errors
///
/// [`ProjectError::Resources`] if the name is not a usable Rust identifier.
fn constant(form: &str) -> Result<String, ProjectError> {
    constant_name(form).map_err(|e| ProjectError::Resources {
        path: PathBuf::from(GENERATED_DIR),
        message: e.to_string(),
    })
}

/// Builds one `match` arm of the generated `window` function.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The window's form name.
/// * `title` - The window's title.
///
/// # Returns
///
/// The arm's source.
///
/// # Errors
///
/// [`ProjectError::Resources`] if the form's name is not a usable Rust identifier.
fn window_arm(file: &FormFile, form: &str, title: &str) -> Result<String, ProjectError> {
    let constant = constant(form)?;
    let (width, height) = file
        .form(form)
        .and_then(|f| file.objects.get(f.root as usize))
        .map_or((super::io::FORM_WIDTH, super::io::FORM_HEIGHT), |root| {
            (root.width, root.height)
        });
    let module = form_module(form);

    Ok(format!(
        "        ids::forms::{constant} => ({form:?}, {title:?}, {width}, {height}, \
         super::{module}_wiring::wire as Wire),\n"
    ))
}

/// Generates `src/generated/windows.rs`, which opens the project's window forms, each as a
/// separate window with its own engine.
///
/// The file holds:
///
/// * `WINDOWS`, the window forms' IDs, and `STARTUP`, the one that opens first;
/// * `window(form)`, which builds a window's engine (the form loaded, its handlers wired) and
///   its window options;
/// * `App`, an application whose `open_window(form)` opens a window by its form ID;
/// * `open_window(ui, form)`, for a handler to open a window after it returns.
///
/// # Arguments
///
/// * `project` - The project.
///
/// # Returns
///
/// The source, or `None` when the project does not set `windows` (it keeps one window, opened
/// by `src/main.rs`).
///
/// # Errors
///
/// The errors of [`Project::window_plan`], and [`ProjectError::Resources`] if the project has no
/// resource file or a window's name is not a usable Rust identifier.
pub fn windows_source(project: &Project) -> Result<Option<String>, ProjectError> {
    let plan = project.window_plan()?;

    if !plan.configured {
        return Ok(None);
    }

    let file = project
        .resource_file()
        .ok_or_else(|| ProjectError::Resources {
            path: PathBuf::from("*.prsc"),
            message: "the project has no resource file".to_string(),
        })?;
    let name = &project.package().name;
    let startup = plan.startup.clone().unwrap_or_default();
    let mut ids = String::new();
    let mut arms = String::new();

    for window in &plan.windows {
        let title = if *window == startup { name } else { window };

        ids.push_str(&format!("ids::forms::{}, ", constant(window)?));
        arms.push_str(&window_arm(file, window, title)?);
    }

    let startup = constant(&startup)?;
    let background = crate::designer::surface::FORM_BACKGROUND;
    let (red, green, blue) = (background.r, background.g, background.b);
    let include = include_path(project);
    let resource_name = include.trim_start_matches("../../");
    let loader = super::devtools::loader_source(resource_name);
    // The backend crate, by the project's feature when it can choose one.
    let select = if project.package().backend.is_some() {
        crate::build::backend::SELECT_SOURCE
    } else {
        crate::build::backend::SDL2_SOURCE
    };

    Ok(Some(format!(
        r#"// Generated by Chassis from the project settings.  Do not edit: this file is rewritten in full.

use super::ids;
use crate::AppState;
use pushrod::color::Color;
use pushrod::engine::{{Engine, Ui}};
use pushrod::error::Error;
use pushrod::form::{{FormFile, FormHandle}};
use pushrod::geometry::size;
use pushrod::resource::FormId;
use pushrod::window::{{WindowId, WindowOptions}};

{select}

/// The resource file, built into the program.
const RESOURCES: &[u8] = include_bytes!("{include}");

{loader}
/// The forms that open as separate windows, in the order the project settings list them.
pub const WINDOWS: &[FormId] = &[{ids}];

/// The window that opens when the application starts.
pub const STARTUP: FormId = ids::forms::{startup};

/// A form's wiring function.
type Wire = fn(&mut Engine<AppState>, &FormHandle);

/// Returns whether a form opens as a window of its own; every other form is a dialog.
///
/// # Arguments
///
/// * `form` - The form's ID.
///
/// # Returns
///
/// `true` if the form is one of [`WINDOWS`].
pub fn is_window(form: FormId) -> bool {{
    WINDOWS.contains(&form)
}}

/// Builds a window's engine: the form loaded from the resource file, with its handlers wired.
///
/// # Arguments
///
/// * `form` - The window's form ID, one of [`WINDOWS`].
///
/// # Returns
///
/// The engine, and the options to open its window with.
///
/// # Errors
///
/// [`Error::FormFile`] if the form is not a window or the resource file cannot be read, and the
/// errors of [`Engine::load_form`].
pub fn window(form: FormId) -> Result<(Engine<AppState>, WindowOptions), Error> {{
    let fail = |message: String| Error::FormFile {{
        path: "{resource_name}".to_string(),
        message,
    }};
    let (name, title, width, height, wire): (&str, &str, u32, u32, Wire) = match form {{
{arms}        _ => return Err(fail(format!("form {{}} is not a window", form.0))),
    }};
    let file = resource_file().map_err(|error| fail(error.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(width, height), 30);

    pushrod_widgets::register(engine.widget_registry());

    let handle = engine.load_form(&file, name)?;

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(handle.root())
        && root.get_color().a == 0
    {{
        root.set_color(Color::RGB({red}, {green}, {blue}));
    }}

    wire(&mut engine, &handle);

    Ok((engine, WindowOptions::new(title, size(width, height))))
}}

/// An application whose windows are the project's window forms, opened by form ID.
pub struct App {{
    app: backend::Application<AppState>,
}}

impl App {{
    /// Starts the application, without opening a window.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state, shared by every window's handlers.
    ///
    /// # Returns
    ///
    /// The application.
    ///
    /// # Errors
    ///
    /// The errors of the backend's `Application::new`.
    pub fn new(state: AppState) -> Result<Self, Error> {{
        Ok(Self {{
            app: backend::Application::new(state)?,
        }})
    }}

    /// Opens a window form as a separate window, with its own engine.
    ///
    /// # Arguments
    ///
    /// * `form` - The window's form ID, such as [`STARTUP`].
    ///
    /// # Returns
    ///
    /// The new window's ID.
    ///
    /// # Errors
    ///
    /// The errors of [`window`], and those of opening the window.
    pub fn open_window(&mut self, form: FormId) -> Result<WindowId, Error> {{
        let (engine, options) = window(form)?;

        self.app.open_window(engine, options)
    }}

    /// Runs until the last window is closed.
    ///
    /// # Returns
    ///
    /// The application state.
    pub fn run(self) -> AppState {{
        self.app.run()
    }}
}}

/// Opens a window form from a handler, after the handler returns.
///
/// # Arguments
///
/// * `ui` - The handler's `Ui` handle.
/// * `form` - The window's form ID, one of [`WINDOWS`].
///
/// # Returns
///
/// The new window's ID.
///
/// # Errors
///
/// The errors of [`window`].
pub fn open_window(ui: &mut Ui<'_, AppState>, form: FormId) -> Result<WindowId, Error> {{
    let (engine, options) = window(form)?;

    Ok(ui.app().open_window(engine, options))
}}
"#
    )))
}
