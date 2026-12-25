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

//! # Project storage
//!
//! Chassis reads and writes a project, and its settings, through one interface,
//! [`ProjectStorage`], so the same code works wherever the files are kept:
//!
//! | Storage | Where the files are | Used by |
//! |---|---|---|
//! | [`FolderStorage`] | a folder on disk, or in the browser's storage ([`browser_storage`](super::browser_storage)) | Chassis |
//! | [`MemoryStorage`] | in memory | zips being checked, and fast tests |
//!
//! Every path given to a storage is relative to the project (its [`root`](ProjectStorage::root))
//! and may not leave it: a path with `..`, a root, or a drive prefix is refused with
//! [`std::io::ErrorKind::InvalidInput`].  Folders need not be created; writing a file creates
//! the folders it is in.
//!
//! This module and [`archive`](super::archive) are the only places in Chassis that touch the
//! file system for a project; `scripts/check_storage.py` fails CI when other code calls
//! `std::fs`.
//!
//! ```mermaid
//! flowchart LR
//!     project[Project, settings, codegen] --> trait[ProjectStorage]
//!     trait --> folder[FolderStorage: a folder on disk or kept by the browser]
//!     trait --> memory[MemoryStorage: memory, tests]
//!     trait --> zip[archive: a whole project as a zip]
//! ```

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

/// What an entry of a folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A file.
    File,
    /// A folder.
    Folder,
}

/// One entry of a folder, as [`ProjectStorage::list`] reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The entry's path, relative to the project (not to the folder listed).
    pub path: PathBuf,
    /// Whether it is a file or a folder.
    pub kind: EntryKind,
}

/// What a storage knows about one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    /// When the file last changed.
    pub modified: SystemTime,
    /// Its size in bytes.
    pub len: u64,
}

/// Where a project's files are kept: a folder on disk, memory, or a browser.
///
/// Paths are relative to the project and may not leave it (see the [module](self) docs).  The
/// empty path is the project folder itself.
pub trait ProjectStorage: Debug + Send + Sync {
    /// Returns the path the project is known by: its folder on disk, or a name for a project
    /// with no folder.  It is shown to the user and used to build the project; files are never
    /// read through it.
    ///
    /// # Returns
    ///
    /// The project's path.
    fn root(&self) -> &Path;

    /// Lists a folder.
    ///
    /// # Arguments
    ///
    /// * `dir` - The folder, relative to the project; empty for the project folder.
    ///
    /// # Returns
    ///
    /// Its files and folders, sorted by path.  Folders below it are not listed.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::NotFound`] if there is no such folder, and
    /// [`io::ErrorKind::InvalidInput`] if `dir` leaves the project.
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>>;

    /// Reads a whole file.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// Its bytes.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::NotFound`] if there is no such file, and
    /// [`io::ErrorKind::InvalidInput`] if `rel` leaves the project.
    fn read(&self, rel: &Path) -> io::Result<Vec<u8>>;

    /// Writes a whole file, replacing any earlier copy and creating the folders it is in.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    /// * `bytes` - The new contents.
    ///
    /// # Returns
    ///
    /// `Ok(())` once written.
    ///
    /// # Errors
    ///
    /// The storage's error if it cannot be written, and [`io::ErrorKind::InvalidInput`] if `rel`
    /// leaves the project or names the project folder.
    fn write(&self, rel: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Removes a file.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once removed.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::NotFound`] if there is no such file, and
    /// [`io::ErrorKind::InvalidInput`] if `rel` leaves the project.
    fn remove(&self, rel: &Path) -> io::Result<()>;

    /// Moves a file, replacing any file already at `to`.
    ///
    /// # Arguments
    ///
    /// * `from` - The file, relative to the project.
    /// * `to` - Its new path, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once moved.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::NotFound`] if there is no file at `from`, and
    /// [`io::ErrorKind::InvalidInput`] if either path leaves the project.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Reports when a file last changed, and its size.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// The file's [`FileInfo`].
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::NotFound`] if there is no such file (a folder is not a file), and
    /// [`io::ErrorKind::InvalidInput`] if `rel` leaves the project.
    fn info(&self, rel: &Path) -> io::Result<FileInfo>;

    /// Reports when a file last changed.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// The time it was last written.
    ///
    /// # Errors
    ///
    /// The errors of [`ProjectStorage::info`].
    fn modified(&self, rel: &Path) -> io::Result<SystemTime> {
        self.info(rel).map(|info| info.modified)
    }

    /// Reads a whole file as UTF-8 text.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// Its text.
    ///
    /// # Errors
    ///
    /// The errors of [`ProjectStorage::read`], and [`io::ErrorKind::InvalidData`] if the file is
    /// not UTF-8.
    fn read_to_string(&self, rel: &Path) -> io::Result<String> {
        String::from_utf8(self.read(rel)?)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the file is not UTF-8 text"))
    }

    /// Says whether a file exists.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project.
    ///
    /// # Returns
    ///
    /// `true` if it is a file; `false` for a folder, nothing, or a path that leaves the project.
    fn is_file(&self, rel: &Path) -> bool {
        self.info(rel).is_ok()
    }

    /// Says whether a folder exists.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project; empty for the project folder.
    ///
    /// # Returns
    ///
    /// `true` if it is a folder.
    fn is_dir(&self, rel: &Path) -> bool {
        self.list(rel).is_ok()
    }

    /// Says whether a file or folder exists.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project.
    ///
    /// # Returns
    ///
    /// `true` if it is a file or a folder.
    fn exists(&self, rel: &Path) -> bool {
        self.is_file(rel) || self.is_dir(rel)
    }

    /// Lists every file of the project, in every folder.
    ///
    /// # Returns
    ///
    /// The files' paths, relative to the project, sorted.
    ///
    /// # Errors
    ///
    /// The errors of [`ProjectStorage::list`].
    fn files(&self) -> io::Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        let mut folders = vec![PathBuf::new()];

        while let Some(dir) = folders.pop() {
            for entry in self.list(&dir)? {
                match entry.kind {
                    EntryKind::File => out.push(entry.path),
                    EntryKind::Folder => folders.push(entry.path),
                }
            }
        }

        out.sort();
        Ok(out)
    }
}

/// Builds the error for a path that leaves the project.
///
/// # Arguments
///
/// * `rel` - The path.
///
/// # Returns
///
/// An [`io::ErrorKind::InvalidInput`] error naming it.
fn outside(rel: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{} is outside the project", rel.display()),
    )
}

/// Checks that a path stays inside the project, and drops its `.` parts.
///
/// # Arguments
///
/// * `rel` - The path, relative to the project.
///
/// # Returns
///
/// The path with only plain names; empty for the project folder.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] if it has a `..`, root, or prefix part.
pub fn contained(rel: &Path) -> io::Result<PathBuf> {
    rel.components()
        .filter(|c| *c != Component::CurDir)
        .map(|c| match c {
            Component::Normal(name) => Ok(name),
            _ => Err(outside(rel)),
        })
        .collect()
}

/// Checks that a path names a file inside the project, not the project folder.
///
/// # Arguments
///
/// * `rel` - The path, relative to the project.
///
/// # Returns
///
/// The path with only plain names.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] if it leaves the project or is empty.
fn file_path(rel: &Path) -> io::Result<PathBuf> {
    let path = contained(rel)?;

    if path.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the project folder is not a file",
        ));
    }

    Ok(path)
}

/// Copies every file of one storage into another.
///
/// # Arguments
///
/// * `from` - Where the files are.
/// * `to` - Where they go; files already there with the same paths are replaced.
///
/// # Returns
///
/// The number of files copied.
///
/// # Errors
///
/// The first error reading `from` or writing `to`.
pub fn copy_project(from: &dyn ProjectStorage, to: &dyn ProjectStorage) -> io::Result<usize> {
    let files = from.files()?;

    for rel in &files {
        to.write(rel, &from.read(rel)?)?;
    }

    Ok(files.len())
}

/// A project kept in a folder: on disk on the desktop, in the browser's storage in a page.
///
/// It behaves as Chassis always has: a file is read from and written to `root.join(rel)`.  A
/// link to a file is followed; a link to a folder is not listed, so a link back to a parent
/// cannot loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderStorage {
    root: PathBuf,
}

impl FolderStorage {
    /// Makes a storage for a folder.  Nothing is read or created until a file is.
    ///
    /// # Arguments
    ///
    /// * `root` - The project folder.
    ///
    /// # Returns
    ///
    /// The storage.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FolderStorage { root: root.into() }
    }

    /// Returns where a project-relative path is on disk.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project.
    ///
    /// # Returns
    ///
    /// The path on disk.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::InvalidInput`] if `rel` leaves the project.
    pub fn path_of(&self, rel: &Path) -> io::Result<PathBuf> {
        Ok(self.root.join(contained(rel)?))
    }

    /// Says whether a path still leads inside the project folder once links are followed.
    ///
    /// # Arguments
    ///
    /// * `rel` - The path, relative to the project; it must exist.
    ///
    /// # Returns
    ///
    /// `true` if it exists and, with every link followed, is inside the project folder.
    pub fn stays_inside(&self, rel: &Path) -> bool {
        let (Ok(path), Ok(root)) = (self.path_of(rel), self.root.canonicalize()) else {
            return false;
        };

        path.canonicalize().is_ok_and(|real| real.starts_with(root))
    }

    /// Says whether the project folder exists and is empty.
    ///
    /// # Returns
    ///
    /// `Ok(true)` if it is empty, `Ok(false)` if it has anything in it, including a hidden file
    /// or a link.
    ///
    /// # Errors
    ///
    /// The file system's error if it cannot be read, such as [`io::ErrorKind::NotFound`].
    pub fn is_empty(&self) -> io::Result<bool> {
        Ok(std::fs::read_dir(&self.root)?.next().is_none())
    }

    /// Creates the project folder and any folders above it.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the folder exists.
    ///
    /// # Errors
    ///
    /// The file system's error if it cannot be created.
    pub fn create(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.root)
    }

    /// Creates a file only if there is none at that path, so a file made at the same moment by
    /// another program is never replaced.
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    /// * `bytes` - Its contents.
    ///
    /// # Returns
    ///
    /// `Ok(())` once created.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::AlreadyExists`] if there is a file there already, and the errors of
    /// [`ProjectStorage::write`].
    pub fn create_new(&self, rel: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write as _;

        let path = self.root.join(file_path(rel)?);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?
            .write_all(bytes)
    }
}

impl ProjectStorage for FolderStorage {
    /// Returns the path the project is known by.
    ///
    /// # Returns
    ///
    /// The project's path.
    fn root(&self) -> &Path {
        &self.root
    }

    /// Lists a folder; see [`ProjectStorage::list`].
    ///
    /// # Arguments
    ///
    /// * `dir` - The folder, relative to the project.
    ///
    /// # Returns
    ///
    /// Its files and folders, sorted by path.
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        let rel = contained(dir)?;
        let mut out = Vec::new();

        for entry in std::fs::read_dir(self.root.join(&rel))? {
            let entry = entry?;
            let path = rel.join(entry.file_name());
            let kind = entry.file_type()?;
            let kind = if kind.is_dir() {
                EntryKind::Folder
            } else if kind.is_file() || std::fs::metadata(entry.path()).is_ok_and(|m| m.is_file()) {
                // A link is listed only when it leads to a file.
                EntryKind::File
            } else {
                continue;
            };

            out.push(Entry { path, kind });
        }

        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Reads a whole file; see [`ProjectStorage::read`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// Its bytes.
    fn read(&self, rel: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(self.path_of(rel)?)
    }

    /// Writes a whole file; see [`ProjectStorage::write`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    /// * `bytes` - The new contents.
    ///
    /// # Returns
    ///
    /// `Ok(())` once written.
    fn write(&self, rel: &Path, bytes: &[u8]) -> io::Result<()> {
        let path = self.root.join(file_path(rel)?);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::write(path, bytes)
    }

    /// Removes a file; see [`ProjectStorage::remove`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once removed.
    fn remove(&self, rel: &Path) -> io::Result<()> {
        std::fs::remove_file(self.root.join(file_path(rel)?))
    }

    /// Moves a file; see [`ProjectStorage::rename`].
    ///
    /// # Arguments
    ///
    /// * `from` - The file, relative to the project.
    /// * `to` - Its new path, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once moved.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let from = self.root.join(file_path(from)?);
        let to = self.root.join(file_path(to)?);

        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::rename(from, to)
    }

    /// Reports when a file last changed, and its size; see [`ProjectStorage::info`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// The file's [`FileInfo`].
    fn info(&self, rel: &Path) -> io::Result<FileInfo> {
        let meta = std::fs::metadata(self.path_of(rel)?)?;

        if !meta.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "not a file"));
        }

        Ok(FileInfo {
            modified: meta.modified()?,
            len: meta.len(),
        })
    }
}

/// One file kept by a [`MemoryStorage`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct MemoryFile {
    /// The file's contents.
    bytes: Vec<u8>,
    /// When it was last written.
    modified: SystemTime,
}

/// A project kept in memory: a zip being checked, and tests that need no disk.
///
/// Folders exist while they hold a file, as in a zip.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    root: PathBuf,
    files: Mutex<BTreeMap<PathBuf, MemoryFile>>,
}

impl MemoryStorage {
    /// Makes an empty storage.
    ///
    /// # Arguments
    ///
    /// * `root` - The path the project is known by, such as its name; nothing is read from it.
    ///
    /// # Returns
    ///
    /// The storage, with no files.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        MemoryStorage {
            root: root.into(),
            files: Mutex::new(BTreeMap::new()),
        }
    }

    /// Locks the files.  A panic while they were locked leaves them as they were, so the lock is
    /// taken back.
    ///
    /// # Returns
    ///
    /// The files, by path.
    fn files(&self) -> MutexGuard<'_, BTreeMap<PathBuf, MemoryFile>> {
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Says how many files the storage holds.
    ///
    /// # Returns
    ///
    /// The number of files.
    pub fn len(&self) -> usize {
        self.files().len()
    }

    /// Says whether the storage holds no files.
    ///
    /// # Returns
    ///
    /// `true` if it is empty.
    pub fn is_empty(&self) -> bool {
        self.files().is_empty()
    }
}

/// Builds a "not found" error for a path.
///
/// # Arguments
///
/// * `rel` - The path.
///
/// # Returns
///
/// An [`io::ErrorKind::NotFound`] error naming it.
fn not_found(rel: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("{}: no such file", rel.display()),
    )
}

impl ProjectStorage for MemoryStorage {
    /// Returns the path the project is known by.
    ///
    /// # Returns
    ///
    /// The project's path.
    fn root(&self) -> &Path {
        &self.root
    }

    /// Lists a folder; see [`ProjectStorage::list`].
    ///
    /// # Arguments
    ///
    /// * `dir` - The folder, relative to the project.
    ///
    /// # Returns
    ///
    /// Its files and folders, sorted by path.
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        let dir = contained(dir)?;
        let files = self.files();
        let mut out: Vec<Entry> = Vec::new();

        for path in files.keys() {
            let Ok(rest) = path.strip_prefix(&dir) else {
                continue;
            };
            let mut parts = rest.components();
            let Some(first) = parts.next() else {
                // `dir` is a file, not a folder.
                return Err(io::Error::new(io::ErrorKind::NotFound, "not a folder"));
            };
            let kind = if parts.next().is_some() {
                EntryKind::Folder
            } else {
                EntryKind::File
            };
            let entry = Entry {
                path: dir.join(first),
                kind,
            };

            if !out.contains(&entry) {
                out.push(entry);
            }
        }

        if out.is_empty() && !dir.as_os_str().is_empty() {
            return Err(not_found(&dir));
        }

        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Reads a whole file; see [`ProjectStorage::read`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// Its bytes.
    fn read(&self, rel: &Path) -> io::Result<Vec<u8>> {
        let rel = contained(rel)?;

        self.files()
            .get(&rel)
            .map(|file| file.bytes.clone())
            .ok_or_else(|| not_found(&rel))
    }

    /// Writes a whole file; see [`ProjectStorage::write`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    /// * `bytes` - The new contents.
    ///
    /// # Returns
    ///
    /// `Ok(())` once written.
    fn write(&self, rel: &Path, bytes: &[u8]) -> io::Result<()> {
        let rel = file_path(rel)?;
        let mut files = self.files();
        let under_file = rel.ancestors().skip(1).any(|a| files.contains_key(a));
        let is_folder = files.keys().any(|p| p != &rel && p.starts_with(&rel));

        if under_file || is_folder {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{}: a file and a folder cannot share a name", rel.display()),
            ));
        }

        files.insert(
            rel,
            MemoryFile {
                bytes: bytes.to_vec(),
                modified: SystemTime::now(),
            },
        );
        Ok(())
    }

    /// Removes a file; see [`ProjectStorage::remove`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once removed.
    fn remove(&self, rel: &Path) -> io::Result<()> {
        let rel = file_path(rel)?;

        self.files()
            .remove(&rel)
            .map(|_| ())
            .ok_or_else(|| not_found(&rel))
    }

    /// Moves a file; see [`ProjectStorage::rename`].
    ///
    /// # Arguments
    ///
    /// * `from` - The file, relative to the project.
    /// * `to` - Its new path, relative to the project.
    ///
    /// # Returns
    ///
    /// `Ok(())` once moved.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let from = file_path(from)?;
        let to = file_path(to)?;
        let file = self.files().remove(&from).ok_or_else(|| not_found(&from))?;
        let bytes = file.bytes.clone();

        self.write(&to, &bytes).inspect_err(|_| {
            // Put the file back, so a refused move changes nothing.
            self.files().insert(from, file);
        })
    }

    /// Reports when a file last changed, and its size; see [`ProjectStorage::info`].
    ///
    /// # Arguments
    ///
    /// * `rel` - The file, relative to the project.
    ///
    /// # Returns
    ///
    /// The file's [`FileInfo`].
    fn info(&self, rel: &Path) -> io::Result<FileInfo> {
        let rel = contained(rel)?;

        self.files()
            .get(&rel)
            .map(|file| FileInfo {
                modified: file.modified,
                len: file.bytes.len() as u64,
            })
            .ok_or_else(|| not_found(&rel))
    }
}
