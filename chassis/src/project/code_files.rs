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

//! # Handler code on Save
//!
//! A handler file is the developer's, so Chassis writes one only with text the developer typed in
//! the [Code tab](crate::code::view), and only when that cannot lose or break anything:
//!
//! * The file on disk must still be the one the text was edited from.  If another editor changed
//!   it since, Save stops.
//! * The text must parse.  Chassis reads the handlers back from the file, and could not open a
//!   project whose handler file has syntax errors.
//!
//! Both are checked before anything on disk changes.
//!
//! ```mermaid
//! flowchart LR
//!     edit[CodeEdit] --> disk{File unchanged on disk?}
//!     disk -->|no| stop[Save stops; nothing is written]
//!     disk -->|yes| parses{Text parses?}
//!     parses -->|no| stop
//!     parses -->|yes| write[Write the handler file]
//!     write --> new{New file?}
//!     new -->|yes| module[Add its mod line to src/forms/mod.rs]
//! ```

use std::path::{Path, PathBuf};

use super::form_files::FORMS_MOD_FILE;
use super::handlers::parse_functions;
use super::io::forms_mod_text;
use super::{HANDLERS_DIR, Project, ProjectError, form_module};

/// One form's handler file as edited in the Code tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeEdit {
    /// The form's stable ID, which a rename keeps.
    pub form: u32,
    /// The file's text when editing began; `None` if there was no file.
    pub original: Option<String>,
    /// The text to write.
    pub text: String,
}

impl Project {
    /// Finds where the handler file of a form is now.  A form renamed since the last save still
    /// has its file under its old name.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's stable ID.
    /// * `name` - The form's name now, for a form added since the last save.
    ///
    /// # Returns
    ///
    /// The path relative to the project; there may be no file there yet.
    pub fn code_path(&self, form: u32, name: &str) -> PathBuf {
        let saved = self
            .resource_file()
            .and_then(|file| file.form_by_id(form))
            .map_or(name, |entry| entry.name.as_str());

        Path::new(HANDLERS_DIR).join(format!("{}.rs", form_module(saved)))
    }

    /// Reads the handler file of a form from disk.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's stable ID.
    /// * `name` - The form's name now.
    ///
    /// # Returns
    ///
    /// The text; `None` if the form has no handler file yet.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Io`] if the file exists but cannot be read as text.
    pub fn read_code(&self, form: u32, name: &str) -> Result<Option<String>, ProjectError> {
        let path = self.root().join(self.code_path(form, name));

        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(ProjectError::Io {
                path,
                message: error.to_string(),
            }),
        }
    }

    /// Checks that an edited handler file can be written: the file on disk is still the one the
    /// edit began from, and the new text parses.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edited file.
    /// * `name` - The form's name now.
    ///
    /// # Returns
    ///
    /// `Ok(())` if it can be written.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Ownership`] if the file changed on disk, [`ProjectError::Handlers`] if the
    /// text has syntax errors, and [`ProjectError::Io`] if the file cannot be read.
    pub fn check_code(&self, edit: &CodeEdit, name: &str) -> Result<(), ProjectError> {
        let rel = self.code_path(edit.form, name);

        if self.read_code(edit.form, name)? != edit.original {
            return Err(Self::refuse(
                &rel,
                "the file was changed outside Chassis since it was opened; put it back, or undo \
                 your changes in the Code tab to load it again",
            ));
        }

        parse_functions(&edit.text, &rel).map(|_| ())
    }

    /// Writes a form's handler file with text the developer edited.  A new file is also declared
    /// in `src/forms/mod.rs`.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's name, which names the file.
    /// * `text` - The text; [`Project::check_code`] has accepted it.
    ///
    /// # Returns
    ///
    /// The file's path, relative to the project.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Io`] if a file cannot be read or written.
    pub(crate) fn write_code(&self, form: &str, text: &str) -> Result<PathBuf, ProjectError> {
        let module = form_module(form);
        let rel = Path::new(HANDLERS_DIR).join(format!("{module}.rs"));
        let is_new = !self.root().join(&rel).exists();

        self.write(&rel, text.as_bytes())?;

        if is_new {
            self.declare_module(form, &module)?;
        }

        Ok(rel)
    }

    /// Adds a handler module to `src/forms/mod.rs`, unless it is declared there already.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's name.
    /// * `module` - Its module.
    ///
    /// # Returns
    ///
    /// `Ok(())` once declared.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Io`] if the file cannot be read or written.
    fn declare_module(&self, form: &str, module: &str) -> Result<(), ProjectError> {
        let rel = Path::new(FORMS_MOD_FILE);
        let path = self.root().join(rel);

        if !path.exists() {
            return self.write(rel, forms_mod_text(&[form]).as_bytes());
        }

        let mut text = std::fs::read_to_string(&path).map_err(|error| ProjectError::Io {
            path,
            message: error.to_string(),
        })?;
        let line = format!("mod {module};");
        let declared = text.lines().any(|l| {
            l.trim()
                .strip_suffix(&line)
                .is_some_and(|before| before.is_empty() || before.starts_with("pub"))
        });

        if declared {
            return Ok(());
        }

        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }

        text.push_str(&format!("pub mod {module};\n"));
        self.write(rel, text.as_bytes())
    }
}
