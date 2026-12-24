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

//! # The backend choice: SDL2 or SDL3
//!
//! A project runs on one of Pushrod's backends: SDL2 (`pushrod-sdl2`) or SDL3
//! (`pushrod-sdl3`).  The choice is a Cargo feature of the project, saved in its `Cargo.toml`:
//!
//! ```toml
//! [dependencies]
//! pushrod-sdl2 = { version = "1.0.85", optional = true }
//! pushrod-sdl3 = { version = "1.0.85", optional = true }
//!
//! [features]
//! default = ["sdl2"]
//! sdl2 = ["dep:pushrod-sdl2"]
//! sdl3 = ["dep:pushrod-sdl3"]
//! ```
//!
//! The code Chassis writes picks the backend crate from the feature ([`SELECT_SOURCE`]), so
//! changing `default` is all it takes: the next **Run** builds with the other backend.  The
//! toolbar shows the choice next to **Run ▶** (**SDL2** and **SDL3**, the chosen one pressed),
//! and so does the **Run** menu.  Choosing one runs [`choose`], which writes `default` with
//! [`Project::set_backend`](crate::project::Project::set_backend) and changes nothing else in
//! the file.
//!
//! ```mermaid
//! flowchart LR
//!     pick[SDL2 or SDL3, next to Run] --> available{Available for the project?}
//!     available -->|no| reason[Alert with the reason]
//!     available -->|yes| write["Cargo.toml: [features] default"]
//!     write --> run[Next Run: cargo build with that backend]
//! ```
//!
//! A project made before Chassis offered the choice has no `sdl2` and `sdl3` features, and its
//! `src/main.rs` names `pushrod_sdl2` itself.  It keeps SDL2: SDL3 is shown as unavailable, and
//! choosing it says why ([`unavailable`]).

use pushrod::engine::Ui;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use toml_edit::{Array, DocumentMut, Item, Value};

use crate::app::{self, ChassisState};
use crate::project::{Package, ProjectError};

/// The source that picks the backend crate from the project's feature, for the top of
/// `src/main.rs` and of the generated code that opens windows.  It names the crate `backend`,
/// as in `backend::run` and `backend::WindowSettings`.  SDL3 wins when both features are on.
pub const SELECT_SOURCE: &str = "// The backend: the `sdl2` or `sdl3` feature of Cargo.toml, which Chassis's backend choice sets.
#[cfg(not(feature = \"sdl3\"))]
use pushrod_sdl2 as backend;
#[cfg(feature = \"sdl3\")]
use pushrod_sdl3 as backend;
";

/// The source that names the backend crate `backend` in a project without the backend
/// features (see [`unavailable`]): always SDL2.
pub const SDL2_SOURCE: &str = "use pushrod_sdl2 as backend;\n";

/// A Pushrod backend a project can run on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Backend {
    /// SDL2, through `pushrod-sdl2`.  The backend of a new project.
    #[default]
    Sdl2,
    /// SDL3, through `pushrod-sdl3`.
    Sdl3,
}

impl Backend {
    /// Every backend, in the order the toolbar and the **Run** menu show them.
    pub const ALL: [Backend; 2] = [Backend::Sdl2, Backend::Sdl3];

    /// Returns the backend's name, as the toolbar and the **Run** menu show it.
    ///
    /// # Returns
    ///
    /// `SDL2` or `SDL3`.
    pub fn label(self) -> &'static str {
        match self {
            Backend::Sdl2 => "SDL2",
            Backend::Sdl3 => "SDL3",
        }
    }

    /// Returns the project's Cargo feature that selects the backend.
    ///
    /// # Returns
    ///
    /// `sdl2` or `sdl3`.
    pub fn feature(self) -> &'static str {
        match self {
            Backend::Sdl2 => "sdl2",
            Backend::Sdl3 => "sdl3",
        }
    }

    /// Returns the Pushrod crate that is the backend.
    ///
    /// # Returns
    ///
    /// `pushrod-sdl2` or `pushrod-sdl3`.
    pub fn package(self) -> &'static str {
        match self {
            Backend::Sdl2 => "pushrod-sdl2",
            Backend::Sdl3 => "pushrod-sdl3",
        }
    }
}

/// Reads the backend a manifest chooses.
///
/// # Arguments
///
/// * `doc` - The parsed `Cargo.toml`.
///
/// # Returns
///
/// [`Backend::Sdl3`] when `[features] default` names `sdl3`, otherwise [`Backend::Sdl2`];
/// `None` when the manifest has no `sdl2` and `sdl3` features, so the project cannot choose.
pub fn read(doc: &DocumentMut) -> Option<Backend> {
    let features = doc.get("features").and_then(Item::as_table_like)?;

    if Backend::ALL
        .iter()
        .any(|b| features.get(b.feature()).is_none())
    {
        return None;
    }

    let names_sdl3 = features
        .get("default")
        .and_then(Item::as_array)
        .is_some_and(|list| {
            list.iter()
                .any(|name| name.as_str() == Some(Backend::Sdl3.feature()))
        });

    Some(if names_sdl3 {
        Backend::Sdl3
    } else {
        Backend::Sdl2
    })
}

/// Sets the backend in manifest text: `[features] default` names the backend's feature in place
/// of the other's, and keeps every other feature it names.  Nothing else changes, comments and
/// layout included.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `backend` - The backend to choose.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the text is not TOML, or has no `sdl2` and `sdl3` features.
pub fn set_feature(text: &str, backend: Backend) -> Result<String, ProjectError> {
    let mut doc: DocumentMut =
        text.parse()
            .map_err(|e: toml_edit::TomlError| ProjectError::Manifest {
                message: e.to_string(),
            })?;

    if read(&doc).is_none() {
        return Err(ProjectError::Manifest {
            message: "[features] has no sdl2 and sdl3 features to choose the backend with"
                .to_string(),
        });
    }

    let features = doc["features"]
        .as_table_like_mut()
        .ok_or_else(|| ProjectError::Manifest {
            message: "[features] is not a table".to_string(),
        })?;
    let mut list = features
        .get("default")
        .and_then(Item::as_array)
        .cloned()
        .unwrap_or_else(Array::new);

    list.retain(|name| {
        !Backend::ALL
            .iter()
            .any(|b| name.as_str() == Some(b.feature()))
    });
    list.insert(0, backend.feature());
    features.insert("default", Item::Value(Value::Array(list)));

    Ok(doc.to_string())
}

/// Says why a backend cannot be chosen for a project.
///
/// # Arguments
///
/// * `package` - The project's manifest data.
/// * `backend` - The backend.
///
/// # Returns
///
/// The reason, or `None` when the backend can be chosen.  SDL2 always can; SDL3 cannot in a
/// project without the `sdl2` and `sdl3` features.
pub fn unavailable(package: &Package, backend: Backend) -> Option<String> {
    if package.backend.is_some() || backend == Backend::Sdl2 {
        return None;
    }

    Some(format!(
        "{} cannot run on {}: its Cargo.toml has no sdl2 and sdl3 features, and its src/main.rs \
         names pushrod_sdl2 itself.  Projects made with this version of Chassis can choose; see \
         \"Choosing the backend\" in Getting started with Chassis.",
        package.name,
        backend.label()
    ))
}

/// Chooses the open project's backend: a backend next to **Run**, or in the **Run** menu.  An
/// unavailable backend is not chosen, and an alert says why.  The toolbar and the menu show the
/// project's backend afterwards.  While a build or the application is running, it does nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `backend` - The backend chosen.
pub fn choose(state: &mut ChassisState, ui: &mut Ui<ChassisState>, backend: Backend) {
    if state.build.is_active() {
        app::refresh(ui, state);
        return;
    }

    let Some(project) = state.project.as_mut() else {
        app::refresh(ui, state);
        return;
    };

    if let Some(reason) = unavailable(project.package(), backend) {
        let title = format!("{} is unavailable", backend.label());

        state.message = format!("{title}: {reason}");
        app::refresh(ui, state);

        let alert = ui.alert(AlertKind::Info, &title, &reason, &["OK"], 0, |_, _, _| {});

        app::float(ui, alert.id());
        return;
    }

    if project.package().backend != Some(backend) {
        state.message = match project.set_backend(backend) {
            Ok(()) => format!(
                "Backend: {} (feature {} in Cargo.toml); the next Run builds with it",
                backend.label(),
                backend.feature()
            ),
            Err(error) => format!("The backend was not changed: {error}"),
        };
    }

    app::refresh(ui, state);
}
