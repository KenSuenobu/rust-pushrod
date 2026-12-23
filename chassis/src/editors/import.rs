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

//! # Importing files from the operating system
//!
//! The [image](super::images) and [file](super::files) editors turn files into resources the
//! same way: the resource is named after the file ([`name_from_path`], made unique with
//! [`unused_name`]), the file is read whole ([`read`]), and files dropped from the operating
//! system on the editor or on its drawer section are imported ([`accept_drops`]).

use std::path::{Path, PathBuf};

use pushrod::dnd::{DragPayload, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormFile;
use pushrod::widget::WidgetId;

use crate::app::ChassisState;
use crate::project::resources::{ResourceError, ResourceKind, validate_name};

/// Turns a file name into a resource name: the file's stem in capitals, with each run of other
/// characters a single `_`.  `app-logo.png` is `APP_LOGO`; with `default` `IMAGE`,
/// `2x icon.png` is `IMAGE_2X_ICON`.
///
/// # Arguments
///
/// * `path` - The file.
/// * `default` - The name used when the stem has no letters or digits, and put before a stem
///   that starts with a digit.
///
/// # Returns
///
/// An identifier.
pub fn name_from_path(path: &Path, default: &str) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut name = String::new();

    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_uppercase());
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }

    let name = name.trim_end_matches('_').to_string();

    match name.chars().next() {
        None => default.to_string(),
        Some(c) if !c.is_ascii_alphabetic() => format!("{default}_{name}"),
        Some(_) => name,
    }
}

/// Returns a name for a new resource that no other resource of its kind has: `base`, else
/// `base_2`, `base_3`, and so on.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind of resource.
/// * `base` - The name wanted.
///
/// # Returns
///
/// The name.
pub fn unused_name(file: &FormFile, kind: ResourceKind, base: &str) -> String {
    let free = |name: &str| validate_name(file, kind, name, None).is_ok();

    if free(base) {
        return base.to_string();
    }

    (2..)
        .map(|n| format!("{base}_{n}"))
        .find(|name| free(name))
        .unwrap_or_default()
}

/// Returns how a file is named in messages: its file name, or the whole path if it has none.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The name, such as `LICENSE.txt`.
pub fn shown_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    )
}

/// Reads a whole file.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The file's bytes.
///
/// # Errors
///
/// A [`ResourceError`] naming the file if it cannot be read (it is missing, or a folder).
pub fn read(path: &Path) -> Result<Vec<u8>, ResourceError> {
    // storage-check: allow (the file comes from where the user chose, outside the project)
    std::fs::read(path).map_err(|e| ResourceError(format!("{}: {e}", shown_name(path))))
}

/// Makes widgets take files dropped from the operating system, and imports them.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `targets` - The widgets that take dropped files, such as an editor's page and its drawer
///   section's header and list.
/// * `import` - Imports the dropped files.
pub fn accept_drops(
    engine: &mut Engine<ChassisState>,
    targets: &[WidgetId],
    import: fn(&mut ChassisState, &mut Ui<ChassisState>, &[PathBuf]),
) {
    for &target in targets {
        engine.set_drop_target(target, DropTarget::new().accepts::<Vec<PathBuf>>());
        engine.on_drop(
            target,
            move |state: &mut ChassisState, ui, payload: &DragPayload| {
                if let Some(paths) = payload.get::<Vec<PathBuf>>() {
                    import(state, ui, paths);
                }
            },
        );
    }
}
