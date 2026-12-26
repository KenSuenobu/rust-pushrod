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

//! # Projects kept in the browser
//!
//! In the [browser](crate::web), a project is a folder below [`HOME`](crate::web::HOME), read and
//! written through [`FolderStorage`] like any other.  The page's script
//! (`chassis/web/projects.js`) puts that folder in the browser's own storage, IndexedDB, through
//! Emscripten's IDBFS: it fills the folder before Chassis starts, and copies it back each time
//! Chassis asks.  [`BrowserStorage`] is Chassis's side of it:
//!
//! * the [`fingerprint`](BrowserStorage::fingerprint) of the folder, which says when there is
//!   something to copy;
//! * the [`Draft`]: the edits not saved yet, so a closed tab doesn't lose them.  Saving is still the
//!   person's choice, and code that doesn't parse, which **Save** refuses, is kept too;
//! * a project's zip, [in](BrowserStorage::import) and [out](BrowserStorage::pack);
//! * the **mailbox**, a folder in the page's memory where the page leaves a zip that was chosen or
//!   dropped, other dropped files, pasted text, and its answers.
//!
//! Nothing here, or in the page's script, sends anything over the network.
//!
//! ```mermaid
//! flowchart LR
//!     edits[Unsaved edits] -->|Draft| home[HOME]
//!     save[Save] --> home
//!     home -->|projects.js| idb[(IndexedDB)]
//!     idb -->|before Chassis starts| home
//!     zip[A zip from the computer] -->|mailbox| import --> home
//!     home --> pack -->|mailbox| download[A zip on the computer]
//! ```

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use pushrod::form::FormFile;
use serde_json::{Value, json};

use super::archive::{ArchiveError, extract_zip, write_zip};
use super::io::crate_name;
use super::storage::{EntryKind, FolderStorage, MemoryStorage, ProjectStorage, copy_project};
use super::{CodeEdit, Project};

/// The settings file, below the home folder.
const SETTINGS: &str = ".config/chassis/settings.json";

/// The draft's resource file, below the home folder.
const DRAFT_RESOURCES: &str = ".config/chassis/draft.prsc";

/// The draft's project and code, below the home folder.
const DRAFT_CODE: &str = ".config/chassis/draft.json";

/// The zip the page received, in the mailbox.
const INCOMING: &str = "open.zip";

/// The zip the page is asked to download, in the mailbox.
const OUTGOING: &str = "download.zip";

/// The page's answer to the last request to keep the projects, in the mailbox.
const ANSWER: &str = "kept";

/// The text pasted into the page, in the mailbox.
#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
const PASTED: &str = "paste";

/// The note that a copying key was pressed in the page, in the mailbox.
#[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
const COPYING: &str = "copy";

/// The folder of the files dropped on the page, in the mailbox.
const DROPPED: &str = "drop";

/// The answer that says the projects are kept; any other text says why they aren't.
const ANSWER_OK: &str = "ok";

/// The folder name of a project whose package name can't be one.
const UNNAMED: &str = "project";

/// The edits of the open project that aren't saved yet.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// The project's folder.
    pub project: PathBuf,
    /// The resource file as edited.
    pub resources: FormFile,
    /// The handler files edited in the Code tab.
    pub code: Vec<CodeEdit>,
}

/// The folder the browser keeps, and the mailbox shared with the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserStorage {
    home: FolderStorage,
    mailbox: FolderStorage,
}

impl BrowserStorage {
    /// Makes the storage and its two folders.
    ///
    /// # Arguments
    ///
    /// * `home` - The folder the browser keeps, which holds the projects.
    /// * `mailbox` - The folder shared with the page, which isn't kept.
    ///
    /// # Returns
    ///
    /// The storage.
    ///
    /// # Errors
    ///
    /// The file system's error if a folder can't be created.
    pub fn new(home: impl Into<PathBuf>, mailbox: impl Into<PathBuf>) -> io::Result<Self> {
        let storage = Self {
            home: FolderStorage::new(home),
            mailbox: FolderStorage::new(mailbox),
        };

        storage.home.create()?;
        storage.mailbox.create()?;
        Ok(storage)
    }

    /// Returns where Chassis's settings are kept in the browser.
    ///
    /// # Arguments
    ///
    /// * `home` - The folder the browser keeps.
    ///
    /// # Returns
    ///
    /// The settings file.
    pub fn settings_path(home: &Path) -> PathBuf {
        home.join(SETTINGS)
    }

    /// Lists the projects kept.
    ///
    /// # Returns
    ///
    /// The folders directly in the home folder that hold a `Cargo.toml`, sorted.
    pub fn projects(&self) -> Vec<PathBuf> {
        self.home
            .list(Path::new(""))
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry.kind == EntryKind::Folder)
            .filter(|entry| self.home.is_file(&entry.path.join("Cargo.toml")))
            .map(|entry| self.home.root().join(entry.path))
            .collect()
    }

    /// Returns the folder the browser keeps.
    ///
    /// # Returns
    ///
    /// Its path.
    pub(crate) fn home(&self) -> &Path {
        self.home.root()
    }

    /// Says whether a folder is one the browser keeps.  The file chooser can leave the home folder,
    /// and what is written elsewhere is gone when the page closes.
    ///
    /// # Arguments
    ///
    /// * `path` - The whole path of the folder; a `..` in it is followed.
    ///
    /// # Returns
    ///
    /// `true` for the home folder and everything below it.
    pub(crate) fn holds(&self, path: &Path) -> bool {
        let mut followed = PathBuf::new();

        for part in path.components() {
            if part == Component::ParentDir {
                followed.pop();
            } else {
                followed.push(part);
            }
        }

        followed.starts_with(self.home.root())
    }

    /// Sums up everything kept, so a change of any file can be noticed.
    ///
    /// # Returns
    ///
    /// The [`fingerprint`] of the home folder.
    ///
    /// # Errors
    ///
    /// The file system's error if a file can't be read.
    pub fn fingerprint(&self) -> io::Result<u64> {
        fingerprint(&self.home)
    }

    /// Writes the draft, replacing the one before.
    ///
    /// # Arguments
    ///
    /// * `draft` - The unsaved edits.
    ///
    /// # Returns
    ///
    /// `Ok(())` once written.
    ///
    /// # Errors
    ///
    /// The file system's error, or [`io::ErrorKind::InvalidData`] if the resource file can't be
    /// written as bytes.
    pub fn write_draft(&self, draft: &Draft) -> io::Result<()> {
        let resources = draft
            .resources
            .to_bytes()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        let code: Vec<Value> = draft
            .code
            .iter()
            .map(|e| json!({ "form": e.form, "original": e.original, "text": e.text }))
            .collect();
        let code = json!({ "project": draft.project.to_string_lossy(), "code": code });

        self.home.write(Path::new(DRAFT_RESOURCES), &resources)?;
        self.home
            .write(Path::new(DRAFT_CODE), code.to_string().as_bytes())
    }

    /// Reads the draft.
    ///
    /// # Returns
    ///
    /// The unsaved edits; `None` if there are none, or they can't be read.
    pub fn read_draft(&self) -> Option<Draft> {
        let resources = self.home.read(Path::new(DRAFT_RESOURCES)).ok()?;
        let code = self.home.read_to_string(Path::new(DRAFT_CODE)).ok()?;
        let code: Value = serde_json::from_str(&code).ok()?;
        let edits: Option<Vec<CodeEdit>> = code
            .get("code")?
            .as_array()?
            .iter()
            .map(|edit| {
                Some(CodeEdit {
                    form: u32::try_from(edit.get("form")?.as_u64()?).ok()?,
                    original: edit
                        .get("original")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    text: edit.get("text")?.as_str()?.to_string(),
                })
            })
            .collect();

        Some(Draft {
            project: PathBuf::from(code.get("project")?.as_str()?),
            resources: FormFile::from_bytes(&resources).ok()?,
            code: edits?,
        })
    }

    /// Removes the draft, if there is one: its edits were saved or thrown away.
    pub fn remove_draft(&self) {
        let _ = self.home.remove(Path::new(DRAFT_CODE));
        let _ = self.home.remove(Path::new(DRAFT_RESOURCES));
    }

    /// Unpacks a project's zip into a folder of its own.  The whole zip is checked, and the project
    /// in it loaded, before anything is written.  A project already kept is never replaced: with
    /// its name taken, the new one becomes `name-2`, and so on.
    ///
    /// # Arguments
    ///
    /// * `zip` - The zip's bytes.
    ///
    /// # Returns
    ///
    /// The new project's folder.
    ///
    /// # Errors
    ///
    /// Why the zip is refused, isn't a project, or can't be written.
    pub fn import(&self, zip: &[u8]) -> Result<PathBuf, String> {
        let unpacked = Arc::new(MemoryStorage::new(UNNAMED));

        extract_zip(zip, unpacked.as_ref()).map_err(|e| e.to_string())?;

        if !unpacked.is_file(Path::new("Cargo.toml")) {
            return Err("the zip has no Cargo.toml, so it is not a Chassis project".to_string());
        }

        let project = Project::load_from(unpacked.clone()).map_err(|e| e.to_string())?;
        let folder = self.free_folder(&project.package().name);

        copy_project(unpacked.as_ref(), &FolderStorage::new(&folder)).map_err(|e| e.to_string())?;
        Ok(folder)
    }

    /// Finds a folder for a new project.
    ///
    /// # Arguments
    ///
    /// * `package` - The project's package name.
    ///
    /// # Returns
    ///
    /// A folder in the home folder that doesn't exist yet, named after the package.
    fn free_folder(&self, package: &str) -> PathBuf {
        let name = crate_name(package).unwrap_or_else(|| UNNAMED.to_string());
        let mut folder = PathBuf::from(&name);
        let mut number = 2;

        while self.home.exists(&folder) {
            folder = PathBuf::from(format!("{name}-{number}"));
            number += 1;
        }

        self.home.root().join(folder)
    }

    /// Packs a project into the zip the page is then asked to download.
    ///
    /// # Arguments
    ///
    /// * `project` - The project; only what is saved goes in.
    ///
    /// # Returns
    ///
    /// The file name to download it as, such as `hello.zip`.
    ///
    /// # Errors
    ///
    /// The errors of [`write_zip`], and [`ArchiveError::Storage`] if the zip can't be left for the
    /// page.
    pub fn pack(&self, project: &Project) -> Result<String, ArchiveError> {
        let zip = write_zip(project.storage().as_ref())?;
        let name = project
            .root()
            .file_name()
            .map_or(UNNAMED.into(), |name| name.to_string_lossy());

        self.mailbox
            .write(Path::new(OUTGOING), &zip)
            .map_err(|e| ArchiveError::Storage(e.to_string()))?;
        Ok(format!("{name}.zip"))
    }

    /// Takes the zip the page received, if one is waiting.
    ///
    /// # Returns
    ///
    /// The zip's bytes, once.
    pub fn take_zip(&self) -> Option<Vec<u8>> {
        self.take(INCOMING)
    }

    /// Takes the page's answer to the last request to keep the projects.
    ///
    /// # Returns
    ///
    /// `Ok(())` once they are kept, or why they can't be; `None` while there is no answer.
    pub fn take_answer(&self) -> Option<Result<(), String>> {
        let answer = String::from_utf8_lossy(&self.take(ANSWER)?).into_owned();

        Some(if answer == ANSWER_OK {
            Ok(())
        } else {
            Err(answer)
        })
    }

    /// Takes the text pasted into the page.
    ///
    /// # Returns
    ///
    /// The text; `None` if nothing was pasted.
    #[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
    pub(crate) fn take_pasted(&self) -> Option<String> {
        Some(String::from_utf8_lossy(&self.take(PASTED)?).into_owned())
    }

    /// Takes the page's note that a key that copies or cuts was pressed.
    ///
    /// # Returns
    ///
    /// `true` if one was.
    #[cfg(any(test, all(target_os = "emscripten", feature = "web")))]
    pub(crate) fn take_copying(&self) -> bool {
        self.take(COPYING).is_some()
    }

    /// Returns the files the page left after a drop, to be removed with
    /// [`remove_dropped`](Self::remove_dropped) once they are read.
    ///
    /// # Returns
    ///
    /// Their paths, by name; empty if nothing was dropped.
    pub(crate) fn dropped(&self) -> Vec<PathBuf> {
        let Ok(entries) = self.mailbox.list(Path::new(DROPPED)) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .into_iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .map(|entry| self.mailbox.root().join(entry.path))
            .collect();

        files.sort();
        files
    }

    /// Removes files that [`dropped`](Self::dropped) returned.
    ///
    /// # Arguments
    ///
    /// * `files` - The files.
    pub(crate) fn remove_dropped(&self, files: &[PathBuf]) {
        for name in files.iter().filter_map(|file| file.file_name()) {
            // One that stays is taken again, which undo puts right.
            let _ = self.mailbox.remove(&Path::new(DROPPED).join(name));
        }
    }

    /// Takes a file out of the mailbox.
    ///
    /// # Arguments
    ///
    /// * `name` - The file.
    ///
    /// # Returns
    ///
    /// Its bytes; `None` if it isn't there.
    fn take(&self, name: &str) -> Option<Vec<u8>> {
        let bytes = self.mailbox.read(Path::new(name)).ok()?;

        self.mailbox.remove(Path::new(name)).ok()?;
        Some(bytes)
    }
}

/// Sums up a storage's files by their paths, sizes, and times of change; nothing is read.
///
/// # Arguments
///
/// * `storage` - The files.
///
/// # Returns
///
/// A number that changes when a file is written, added, moved, or removed.
///
/// # Errors
///
/// The storage's error if a folder can't be listed.
pub fn fingerprint(storage: &dyn ProjectStorage) -> io::Result<u64> {
    let mut hasher = DefaultHasher::new();

    for path in storage.files()? {
        let info = storage.info(&path)?;

        (path, info.len, info.modified).hash(&mut hasher);
    }

    Ok(hasher.finish())
}
