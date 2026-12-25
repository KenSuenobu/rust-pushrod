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

//! # Project settings
//!
//! The choices a project makes about its platform, saved in `[package.metadata.chassis]` of its
//! `Cargo.toml`, and chosen in **Project ▸ Project Settings…**
//! ([`project_settings`](crate::project_settings)).
//!
//! ```toml
//! [package.metadata.chassis]
//! resources = "demo.prsc"
//! file_chooser = "native"
//! ```
//!
//! | Setting | Values | Without it |
//! |---|---|---|
//! | `file_chooser` | `"pushrod"`, Pushrod's chooser everywhere; `"native"`, the system's Open and Save dialogs on Windows and macOS, and Pushrod's chooser elsewhere | `"pushrod"` |
//!
//! The generated wiring ([`wiring`](crate::codegen::wiring)) makes the choice when the
//! application starts, so no code the developer wrote changes.  The designer's own choosers are
//! always Pushrod's.
//!
//! ```mermaid
//! flowchart LR
//!     dialog[Project Settings] --> manifest["Cargo.toml: file_chooser"]
//!     manifest --> wiring[src/generated/*_wiring.rs]
//!     wiring --> app[set_file_chooser_style when the application starts]
//! ```

use std::path::Path;

use pushrod::file_dialog::FileChooserStyle;
use toml_edit::{DocumentMut, InlineTable, Item, Table, TableLike, value};

use super::{Project, ProjectError};

/// The key of the file chooser setting in `[package.metadata.chassis]`.
const FILE_CHOOSER_KEY: &str = "file_chooser";

/// The value that chooses Pushrod's chooser.
const PUSHROD_VALUE: &str = "pushrod";

/// The value that chooses the system's dialogs where there are any.
const NATIVE_VALUE: &str = "native";

/// Reads the file chooser setting.
///
/// # Arguments
///
/// * `chassis` - The manifest's `[package.metadata.chassis]`, if it has one.
///
/// # Returns
///
/// The style; [`FileChooserStyle::Pushrod`] without the setting.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the setting is neither `"pushrod"` nor `"native"`.
pub(crate) fn read_file_chooser(
    chassis: Option<&dyn TableLike>,
) -> Result<FileChooserStyle, ProjectError> {
    let Some(item) = chassis.and_then(|table| table.get(FILE_CHOOSER_KEY)) else {
        return Ok(FileChooserStyle::Pushrod);
    };

    match item.as_str() {
        Some(PUSHROD_VALUE) => Ok(FileChooserStyle::Pushrod),
        Some(NATIVE_VALUE) => Ok(FileChooserStyle::NativeWhereAvailable),
        _ => Err(ProjectError::Manifest {
            message: format!(
                "[package.metadata.chassis] file_chooser must be \"{PUSHROD_VALUE}\" or \
                 \"{NATIVE_VALUE}\""
            ),
        }),
    }
}

/// Returns a table inside another, adding an empty one if it is missing.
///
/// # Arguments
///
/// * `parent` - The table that holds it.
/// * `key` - Its name.
/// * `inline` - Whether `parent` is an inline table, which can only hold inline tables.
///
/// # Returns
///
/// The table, and whether it is an inline table.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if `key` holds something that is not a table.
fn child_table<'a>(
    parent: &'a mut dyn TableLike,
    key: &str,
    inline: bool,
) -> Result<(&'a mut dyn TableLike, bool), ProjectError> {
    let item = parent.entry(key).or_insert_with(|| {
        if inline {
            value(InlineTable::new())
        } else {
            let mut table = Table::new();

            // No header of its own unless it gets a value.
            table.set_implicit(true);
            Item::Table(table)
        }
    });
    let inline = item.is_inline_table();
    let table = item
        .as_table_like_mut()
        .ok_or_else(|| ProjectError::Manifest {
            message: format!("`{key}` is not a table"),
        })?;

    Ok((table, inline))
}

/// Sets the file chooser setting in manifest text.  Pushrod's chooser, the default, removes the
/// setting.  Nothing else changes, comments and layout included.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `style` - The style to choose.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the text is not TOML, or `package`, `metadata`, or `chassis`
/// is not a table.
fn write_file_chooser(text: &str, style: FileChooserStyle) -> Result<String, ProjectError> {
    let mut doc: DocumentMut =
        text.parse()
            .map_err(|e: toml_edit::TomlError| ProjectError::Manifest {
                message: e.to_string(),
            })?;
    let (package, inline) = child_table(doc.as_table_mut(), "package", false)?;
    let (metadata, inline) = child_table(package, "metadata", inline)?;
    let (chassis, _) = child_table(metadata, "chassis", inline)?;

    if style == FileChooserStyle::NativeWhereAvailable {
        chassis.insert(FILE_CHOOSER_KEY, value(NATIVE_VALUE));
    } else {
        chassis.remove(FILE_CHOOSER_KEY);
    }

    Ok(doc.to_string())
}

impl Project {
    /// Chooses which file chooser the project's application shows: saves the choice in
    /// `Cargo.toml` (see [`settings`](super::settings)) and keeps the rest of the file as it was.
    /// The generated code follows at the next [`generate`](crate::cli::generate).
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// `Ok(())` once `Cargo.toml` is written.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if `Cargo.toml` is not TOML or its Chassis settings are not a
    /// table, and [`ProjectError::Io`] if it cannot be read or written.
    pub fn set_file_chooser(&mut self, style: FileChooserStyle) -> Result<(), ProjectError> {
        let rel = Path::new("Cargo.toml");
        let text = write_file_chooser(&self.read_string(rel)?, style)?;

        self.write(rel, text.as_bytes())?;
        self.package.file_chooser = style;
        Ok(())
    }
}
