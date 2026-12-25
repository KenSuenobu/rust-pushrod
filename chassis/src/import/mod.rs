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

//! # Importing forms from other tools
//!
//! **File ▸ Import Form…** and `chassis import` bring in forms another tool saved.  A
//! [`Reader`] turns a file into a common [model]; the reader's [table](matching::Table) matches
//! the model's widgets, properties, and events to Pushrod's; and a [report] says what came
//! across, what changed, and what is not supported.  A widget with no match becomes a labelled
//! placeholder, so nothing vanishes.
//!
//! ```mermaid
//! flowchart LR
//!     file[A file] -->|"Reader::read"| model[ImportedForm]
//!     model -->|"matching::convert"| forms[Forms in the resource file]
//!     model -->|"matching::convert"| report[Report]
//!     model -->|"matching::convert"| code[Handler files]
//!     forms --> dialog[Import Form dialog]
//!     report --> dialog
//!     forms --> cli[chassis import]
//!     report --> cli
//! ```
//!
//! To add a format, implement [`Reader`] and list it in [`READERS`]; the dialog, the command
//! line, and the file chooser then take its files.  Give it a fuzz target too.
//!
//! Files are untrusted.  One larger than [`MAX_FILE_BYTES`] is not read, one with more than
//! [`MAX_FORMS`] forms or [`MAX_WIDGETS`] widgets, or with widgets deeper than [`MAX_DEPTH`], is
//! refused, and a damaged file is an [`ImportError`].

use std::io::Read;
use std::path::{Path, PathBuf};

use pushrod::form::FormFile;
use pushrod::registry::WidgetRegistry;

use crate::editors::import::shown_name;

mod captions;
pub mod code;
pub mod delphi;
pub mod dialog;
pub mod gem;
pub mod matching;
pub mod model;
pub mod outline;
pub mod pictures;
pub mod report;
pub mod vb;

use matching::{CodeOf, Imported, Table};
use model::ImportedForm;

/// The largest file read, in bytes.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// The largest file read from beside a form, such as the pictures of a Visual Basic form, in bytes.
pub const MAX_BESIDE_BYTES: u64 = 16 * 1024 * 1024;

/// The most forms a file may have.  Naming a form checks it against every other one, so many forms
/// with the same name would take very long.
pub const MAX_FORMS: usize = 256;

/// The most widgets a file's forms may have together.
pub const MAX_WIDGETS: usize = 5000;

/// The deepest widgets may be inside each other.
pub const MAX_DEPTH: usize = 32;

/// The most files read from one folder.
pub const MAX_FILES: usize = 1000;

/// The deepest folders are searched.
const MAX_FOLDERS_DEEP: usize = 32;

/// Why a file was not imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError(pub String);

impl std::fmt::Display for ImportError {
    /// Writes the message.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImportError {}

/// Returns a file beside the one being read, from its name, or why it cannot be read.  A name that
/// is only an ending, such as `.pas`, stands for the name of the file being read with that ending.
pub type Beside<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// Reads one format.
pub trait Reader: Sync {
    /// Returns the format's name.
    ///
    /// # Returns
    ///
    /// The name, such as `Form outline`.
    fn name(&self) -> &'static str;

    /// Returns how the names of the format's files end.
    ///
    /// # Returns
    ///
    /// The endings, such as `.form.json`, compared without regard to case.
    fn extensions(&self) -> &'static [&'static str];

    /// Returns what the format's names become in Pushrod.
    ///
    /// # Returns
    ///
    /// The table.
    fn table(&self) -> &'static Table;

    /// Reads a file.  It must not panic, whatever the bytes are, and must put everything it
    /// finds into the forms or their [notes](ImportedForm::notes).
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file.
    ///
    /// # Returns
    ///
    /// The forms in it.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] saying what is wrong with a damaged file.
    fn read(&self, bytes: &[u8]) -> Result<Vec<ImportedForm>, ImportError>;

    /// Reads a file whose format keeps some of a form in files beside it.  A format that does not
    /// need not implement this.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file.
    /// * `beside` - Returns a file beside it.  One that is missing goes into the notes; it is no
    ///   error.
    ///
    /// # Returns
    ///
    /// The forms in it.
    ///
    /// # Errors
    ///
    /// The errors of [`read`](Self::read).
    fn read_with(
        &self,
        bytes: &[u8],
        beside: &Beside<'_>,
    ) -> Result<Vec<ImportedForm>, ImportError> {
        let _ = beside;

        self.read(bytes)
    }
}

/// Every format Chassis reads.
pub static READERS: &[&dyn Reader] = &[
    &outline::Outline,
    &vb::VisualBasic,
    &delphi::Delphi,
    &gem::Gem,
];

/// Finds the reader of a file, from how its name ends.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The reader; `None` for a file no reader takes.
pub fn reader_for(path: &Path) -> Option<&'static dyn Reader> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();

    READERS
        .iter()
        .copied()
        .find(|r| r.extensions().iter().any(|e| name.ends_with(e)))
}

/// Returns the file chooser's filter for every format.
///
/// # Returns
///
/// The patterns, such as `*.form.json`, separated by commas.
pub fn file_filter() -> String {
    READERS
        .iter()
        .flat_map(|r| r.extensions())
        .map(|e| format!("*{e}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Reads a file, if it is one and is not too large.
///
/// # Arguments
///
/// * `path` - The file.
/// * `most` - The most bytes it may have.
///
/// # Returns
///
/// Its bytes.
///
/// # Errors
///
/// A message saying why it was not read.
fn read_bytes(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();

    // Opening a pipe or a device could wait forever.
    // storage-check: allow (the file comes from where the user chose, outside the project)
    let kind = std::fs::metadata(path).map_err(|e| e.to_string())?;

    // storage-check: allow (this asks the metadata already read, not the disk)
    if !kind.is_file() {
        return Err("it is not a file".to_string());
    }

    // storage-check: allow (the file comes from where the user chose, outside the project)
    std::fs::File::open(path)
        .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;

    if bytes.len() as u64 > most {
        return Err(format!("it is larger than {} MB", most / (1024 * 1024)));
    }

    Ok(bytes)
}

/// Reads a file in the same folder as another.  The name comes from an untrusted file, so it must
/// be a plain one: nothing outside the folder is read.
///
/// # Arguments
///
/// * `path` - The other file.
/// * `name` - The file's name, compared without regard to case when no file has it exactly.  Only an
///   ending, such as `.pas`, means the other file's name with that ending.
///
/// # Returns
///
/// Its bytes.
///
/// # Errors
///
/// A message saying why it was not read, such as that it is not there.
fn read_beside(path: &Path, name: &str) -> Result<Vec<u8>, String> {
    let missing = || "it is not beside the form".to_string();

    let same = name
        .strip_prefix('.')
        .filter(|ending| !ending.is_empty() && ending.chars().all(|c| c.is_ascii_alphanumeric()))
        .and_then(|_| path.file_stem())
        .map(|stem| format!("{}{name}", stem.to_string_lossy()));
    // The other file's own name is no untrusted one.
    let own = same.is_some();
    let name = same.as_deref().unwrap_or(name);

    if own {
        // Its folder has it, whatever is in it.
    } else if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':', '\0']) {
        return Err(missing());
    }

    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    // storage-check: allow (the folder is where the user chose the form, outside the project)
    let entries = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
    let mut found = None;

    for entry in entries.flatten() {
        let entry_name = entry.file_name().to_string_lossy().to_string();

        if entry_name == name {
            found = Some(entry.path());
            break;
        }

        if entry_name.to_lowercase() == name.to_lowercase() {
            found = Some(entry.path());
        }
    }

    read_bytes(&found.ok_or_else(missing)?, MAX_BESIDE_BYTES)
}

/// Reads the forms of a file.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// Its reader, and the forms.
///
/// # Errors
///
/// An [`ImportError`] naming the file when no reader takes it, it cannot be read, it is larger
/// than [`MAX_FILE_BYTES`], or it is damaged.
pub fn read_file(path: &Path) -> Result<(&'static dyn Reader, Vec<ImportedForm>), ImportError> {
    let named = |message: String| ImportError(format!("{}: {message}", shown_name(path)));
    let reader = reader_for(path).ok_or_else(|| {
        named(format!(
            "Chassis cannot import this kind of file; it takes {}",
            file_filter()
        ))
    })?;
    let bytes = read_bytes(path, MAX_FILE_BYTES).map_err(named)?;
    let forms = reader
        .read_with(&bytes, &|name| read_beside(path, name))
        .map_err(|e| named(e.0))?;

    Ok((reader, forms))
}

/// Reads a file and adds its forms to a resource file.
///
/// # Arguments
///
/// * `path` - The file.
/// * `file` - The resource file; it is not changed.
/// * `registry` - The widget registry.
/// * `code_of` - Returns a form's handler file as it is now, from its ID and name.
///
/// # Returns
///
/// The result.
///
/// # Errors
///
/// The errors of [`read_file`] and [`matching::convert`], naming the file.
pub fn import_file(
    path: &Path,
    file: &FormFile,
    registry: &WidgetRegistry,
    code_of: &CodeOf<'_>,
) -> Result<Imported, ImportError> {
    let (reader, forms) = read_file(path)?;

    matching::convert(file, registry, reader.table(), &forms, code_of)
        .map_err(|e| ImportError(format!("{}: {e}", shown_name(path))))
}

/// Lists the files under a folder that a reader takes, in order of their paths.  Links are not
/// followed, and folders whose names start with a dot are passed over.
///
/// # Arguments
///
/// * `folder` - The folder.
///
/// # Returns
///
/// The files.
///
/// # Errors
///
/// An [`ImportError`] if a folder cannot be listed, folders are too deep inside each other, or
/// there are more than [`MAX_FILES`] files.
pub fn files_in(folder: &Path) -> Result<Vec<PathBuf>, ImportError> {
    let mut files = Vec::new();
    let mut folders = vec![(folder.to_path_buf(), 0)];

    while let Some((dir, depth)) = folders.pop() {
        let failed = |e: std::io::Error| ImportError(format!("{}: {e}", dir.display()));

        // storage-check: allow (the folder comes from where the user chose, outside the project)
        for entry in std::fs::read_dir(&dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let kind = entry.file_type().map_err(failed)?;
            let path = entry.path();
            // storage-check: allow (these ask the entry already read, not the disk)
            let (is_folder, is_file) = (kind.is_dir(), kind.is_file());

            if is_folder {
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }

                if depth >= MAX_FOLDERS_DEEP {
                    return Err(ImportError(format!(
                        "{}: its folders are more than {MAX_FOLDERS_DEEP} deep",
                        folder.display()
                    )));
                }

                folders.push((path, depth + 1));
            } else if is_file && reader_for(&path).is_some() {
                files.push(path);
            }

            if files.len() > MAX_FILES {
                return Err(ImportError(format!(
                    "{}: it has more than {MAX_FILES} files to import",
                    folder.display()
                )));
            }
        }
    }

    files.sort();
    Ok(files)
}
