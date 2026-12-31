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

//! # The crate's `Cargo.toml`
//!
//! Chassis reads the manifest with `toml_edit`.  It writes four things: the backend feature,
//! `[features] default`, when the backend is chosen
//! ([`Project::set_backend`](super::Project::set_backend)), the file chooser setting
//! ([`Project::set_file_chooser`](super::Project::set_file_chooser)), a Flatpak's filesystem
//! access ([`Project::set_filesystem`](super::Project::set_filesystem)), and the run settings
//! ([`Project::set_run_settings`](super::Project::set_run_settings)).

use std::path::Path;

use pushrod::file_dialog::FileChooserStyle;
use toml_edit::DocumentMut;

use crate::build::backend::{self, Backend};

use super::error::ProjectError;
use super::run::{self, RunSettings};
use super::settings::{self, FlatpakSettings};
use super::storage::ProjectStorage;

/// The parts of `Cargo.toml` the project model uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The crate's name.
    pub name: String,
    /// The crate's version.
    pub version: String,
    /// The resource file named by `[package.metadata.chassis] resources`, relative to the project.
    pub resources: Option<String>,
    /// The forms that open as separate windows, named by `[package.metadata.chassis] windows`.
    /// `None` when the key is missing: the project has one window (see
    /// [`windows`](super::windows)).
    pub windows: Option<Vec<String>>,
    /// The window that opens first, named by `[package.metadata.chassis] startup`.
    pub startup: Option<String>,
    /// The backend that `[features] default` chooses (see [`backend`]); `None` when the
    /// manifest has no `sdl2` and `sdl3` features, so the project always runs on SDL2.
    pub backend: Option<Backend>,
    /// The file chooser the application shows, named by `[package.metadata.chassis]
    /// file_chooser` (see [`settings`](super::settings)).
    pub file_chooser: FileChooserStyle,
    /// How the project is packaged as a Flatpak, from `[package.metadata.chassis.flatpak]`.
    pub flatpak: FlatpakSettings,
    /// How the application is started, from `[package.metadata.chassis.run]` (see
    /// [`run`](super::run)).
    pub run: RunSettings,
    /// Whether `[features]` has `devtools`, so builds for running and debugging start Pushrod's
    /// devtools agent (see [`devtools`](super::devtools)).
    pub devtools: bool,
}

impl Package {
    /// Reads the manifest of a project.
    ///
    /// # Arguments
    ///
    /// * `storage` - The project.
    /// * `rel` - The `Cargo.toml` file, relative to the project.
    ///
    /// # Returns
    ///
    /// The package.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Io`] if the file cannot be read, and [`ProjectError::Manifest`] if it is
    /// not TOML or has no `[package]` with a `name`.
    pub fn read(storage: &dyn ProjectStorage, rel: &Path) -> Result<Self, ProjectError> {
        let text = storage.read_to_string(rel).map_err(|e| ProjectError::Io {
            path: storage.root().join(rel),
            message: e.to_string(),
        })?;

        Self::parse(&text)
    }

    /// Parses manifest text.
    ///
    /// # Arguments
    ///
    /// * `text` - The contents of a `Cargo.toml`.
    ///
    /// # Returns
    ///
    /// The package.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if the text is not TOML, has no `[package]` with a `name`,
    /// its `windows` setting is not a list of form names, its `file_chooser` setting is not
    /// `"pushrod"` or `"native"`, or a `flatpak` or `run` setting has the wrong type.
    pub fn parse(text: &str) -> Result<Self, ProjectError> {
        let doc: DocumentMut =
            text.parse()
                .map_err(|e: toml_edit::TomlError| ProjectError::Manifest {
                    message: e.to_string(),
                })?;
        let package = doc
            .get("package")
            .and_then(|p| p.as_table_like())
            .ok_or_else(|| ProjectError::Manifest {
                message: "no [package] table".to_string(),
            })?;
        let name = package
            .get("name")
            .and_then(|n| n.as_str())
            .ok_or_else(|| ProjectError::Manifest {
                message: "[package] has no name".to_string(),
            })?;
        let version = package
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("0.0.0");
        let chassis = package
            .get("metadata")
            .and_then(|m| m.as_table_like())
            .and_then(|m| m.get("chassis"))
            .and_then(|c| c.as_table_like());
        let text_of = |key: &str| {
            chassis
                .and_then(|c| c.get(key))
                .and_then(|r| r.as_str())
                .map(str::to_string)
        };
        let windows = match chassis.and_then(|c| c.get("windows")) {
            None => None,
            Some(item) => {
                let names: Option<Vec<String>> = item.as_array().and_then(|list| {
                    list.iter()
                        .map(|name| name.as_str().map(str::to_string))
                        .collect()
                });

                Some(names.ok_or_else(|| {
                    ProjectError::Manifest {
                        message: "[package.metadata.chassis] windows must be a list of form names"
                            .to_string(),
                    }
                })?)
            }
        };

        Ok(Package {
            name: name.to_string(),
            version: version.to_string(),
            resources: text_of("resources"),
            windows,
            startup: text_of("startup"),
            backend: backend::read(&doc),
            file_chooser: settings::read_file_chooser(chassis)?,
            flatpak: settings::read_flatpak(chassis)?,
            run: run::read_run(chassis)?,
            devtools: super::devtools::has_feature(&doc),
        })
    }
}
