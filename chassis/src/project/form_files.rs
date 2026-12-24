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

//! # Form files on Save
//!
//! Renaming or deleting a form changes only the resource file in memory; Save brings the files
//! on disk along, so they always agree with the saved resource file.  Forms are matched by their
//! stable ID, so a rename is told apart from a delete and an add.
//!
//! | Change | On Save |
//! |---|---|
//! | A form is renamed | `src/forms/<old>.rs` becomes `src/forms/<new>.rs`, and its property bindings name the new ID module; its `mod` line in `src/forms/mod.rs` and, in `src/main.rs`, the form's name in quotes and `<old>_wiring` are changed to match.  Nothing else in those files is touched. |
//! | A form is deleted | its handler file is kept (Chassis never deletes the developer's code); its generated wiring is removed. |
//! | Either | the old `src/generated/<old>_wiring.rs` is removed, and `src/generated/` is regenerated. |
//!
//! ```mermaid
//! flowchart LR
//!     saved[Saved resource file] --> diff[form_changes, by form ID]
//!     edited[Edited resource file] --> diff
//!     diff --> renamed[Renamed: move handler file, fix mod.rs and main.rs]
//!     diff --> removed[Deleted: keep handler file]
//!     renamed --> stale[Remove the old generated wiring]
//!     removed --> stale
//! ```

use std::path::{Path, PathBuf};

use pushrod::form::FormFile;

use super::{HANDLERS_DIR, Ownership, Project, ProjectError, form_module};
use crate::codegen::wiring::wiring_path;
use crate::designer::from_struct::binding_path;

/// The project-relative path of the module list of the handler files.
pub const FORMS_MOD_FILE: &str = "src/forms/mod.rs";

/// The project-relative path of the program's entry point.
pub const MAIN_FILE: &str = "src/main.rs";

/// What happened to the forms between the saved resource file and the edited one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormChanges {
    /// The forms renamed, as `(old name, new name)`, in the edited file's order.
    pub renamed: Vec<(String, String)>,
    /// The names of the forms deleted.
    pub removed: Vec<String>,
}

/// Compares two versions of a resource file's forms by their stable IDs.
///
/// # Arguments
///
/// * `saved` - The resource file as last saved.
/// * `edited` - The resource file about to be saved.
///
/// # Returns
///
/// The renamed and deleted forms.  Added forms need nothing on disk, so they are not listed.
pub fn form_changes(saved: &FormFile, edited: &FormFile) -> FormChanges {
    let renamed = edited
        .forms
        .iter()
        .filter_map(|form| {
            let old = saved.form_by_id(form.id)?;

            (old.name != form.name).then(|| (old.name.clone(), form.name.clone()))
        })
        .collect();
    let removed = saved
        .forms
        .iter()
        .filter(|form| edited.form_by_id(form.id).is_none())
        .map(|form| form.name.clone())
        .collect();

    FormChanges { renamed, removed }
}

/// Replaces every whole-word occurrence of an identifier in source text.
///
/// # Arguments
///
/// * `text` - The source text.
/// * `old` - The identifier to replace.
/// * `new` - Its replacement.
///
/// # Returns
///
/// The text, changed only where `old` stands alone (not inside a longer identifier).
pub fn replace_identifier(text: &str, old: &str, new: &str) -> String {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = rest.find(old) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + old.len()..].chars().next();

        out.push_str(&rest[..at]);
        out.push_str(
            if before.is_some_and(is_ident) || after.is_some_and(is_ident) {
                old
            } else {
                new
            },
        );
        rest = &rest[at + old.len()..];
    }

    out.push_str(rest);
    out
}

impl Project {
    /// Reads a project file as text.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project.
    ///
    /// # Returns
    ///
    /// The text, or `None` if the file does not exist or is not text.
    fn read_text(&self, rel: &Path) -> Option<String> {
        self.storage.read_to_string(rel).ok()
    }

    /// Brings the files of a renamed form along on Save: moves its handler file to the new
    /// module's name, and changes the form's `mod` line in `src/forms/mod.rs`, and its name in
    /// quotes and its wiring module in `src/main.rs`.  Nothing else in those files changes.
    ///
    /// # Arguments
    ///
    /// * `old` - The form's name in the saved resource file.
    /// * `new` - Its new name.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the files are changed (a file that does not exist is skipped).
    ///
    /// # Errors
    ///
    /// [`ProjectError::Ownership`] if the new handler file already exists (it is never
    /// overwritten), and [`ProjectError::Io`] if a file cannot be moved or written.
    pub fn rename_form_files(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        let (old_module, new_module) = (form_module(old), form_module(new));

        if old_module != new_module {
            let from = Path::new(HANDLERS_DIR).join(format!("{old_module}.rs"));
            let to = Path::new(HANDLERS_DIR).join(format!("{new_module}.rs"));

            if self.storage.exists(&from) {
                if self.storage.exists(&to) {
                    return Err(Self::refuse(
                        &to,
                        "the handler file exists and belongs to the developer",
                    ));
                }

                self.storage
                    .rename(&from, &to)
                    .map_err(|e| self.io_error(&from, e))?;

                // The property bindings name the form's ID module.
                if let Some(text) = self.read_text(&to) {
                    let changed =
                        crate::inspector::bindings::rename_module(&text, &old_module, &new_module);
                    // So do the common actions that set a property.
                    let changed = crate::inspector::behaviors::rename_module(
                        &changed,
                        &old_module,
                        &new_module,
                    );

                    if changed != text {
                        self.write(&to, changed.as_bytes())?;
                    }
                }
            }

            let mods = Path::new(FORMS_MOD_FILE);

            if let Some(text) = self.read_text(mods) {
                let changed = replace_identifier(&text, &old_module, &new_module);

                if changed != text {
                    self.write(mods, changed.as_bytes())?;
                }
            }
        }

        let main = Path::new(MAIN_FILE);

        if let Some(text) = self.read_text(main) {
            let changed = replace_identifier(
                &text.replace(&format!("\"{old}\""), &format!("\"{new}\"")),
                &format!("{old_module}_wiring"),
                &format!("{new_module}_wiring"),
            );

            if changed != text {
                self.write(main, changed.as_bytes())?;
            }
        }

        self.reload_handlers()
    }

    /// Removes a file under `src/generated` that is no longer generated.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path relative to the project; it must be inside `src/generated`.
    ///
    /// # Returns
    ///
    /// `true` if a file was removed; `false` if there was none.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Ownership`] if `rel` is not inside `src/generated`, and
    /// [`ProjectError::Io`] if the file cannot be removed.
    pub fn remove_generated(&self, rel: impl AsRef<Path>) -> Result<bool, ProjectError> {
        let rel = rel.as_ref();

        if self.ownership(rel) != Ownership::Generated {
            return Err(Self::refuse(
                rel,
                "only files under src/generated belong to Chassis",
            ));
        }

        if !self.storage.exists(rel) {
            return Ok(false);
        }

        self.storage
            .remove(rel)
            .map_err(|e| self.io_error(rel, e))?;
        Ok(true)
    }
}

/// Returns the generated wiring and binding files that the edited resource file no longer needs: those of
/// renamed and deleted forms whose module is not used by a form that remains.
///
/// # Arguments
///
/// * `changes` - The renamed and deleted forms.
/// * `edited` - The resource file about to be saved.
///
/// # Returns
///
/// The wiring files to remove, relative to the project.
pub fn stale_wiring(changes: &FormChanges, edited: &FormFile) -> Vec<PathBuf> {
    let live: Vec<String> = edited.forms.iter().map(|f| form_module(&f.name)).collect();

    changes
        .renamed
        .iter()
        .map(|(old, _)| old)
        .chain(&changes.removed)
        .filter(|name| !live.contains(&form_module(name)))
        .flat_map(|name| [wiring_path(name), binding_path(name)])
        .collect()
}
