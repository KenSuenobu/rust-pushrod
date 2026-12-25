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

//! # A whole project as a zip
//!
//! [`write_zip`] packs every file of a [`ProjectStorage`] into a zip, and [`read_zip`] reads one
//! back, so a project can leave Chassis in the browser and come back.  A zip is a stranger's
//! file, so [`read_zip`] checks all of it before anything is written, and refuses:
//!
//! * a zip larger than [`MAX_ZIP_BYTES`], with more than [`MAX_FILES`] files, a file larger
//!   than [`MAX_FILE_BYTES`], or more than [`MAX_TOTAL_BYTES`] in all once unpacked;
//! * a path that leaves the project: `..`, a leading `/`, a drive such as `C:`, or a `\`;
//! * the same path twice, or a file where another file needs a folder;
//! * links, encrypted files, ZIP64, zips split over several disks, and any compression but
//!   none (stored) and deflate;
//! * a file whose size or checksum does not match what the zip says.
//!
//! A zip whose files are all in one folder, with the project's `Cargo.toml` directly in that
//! folder, is read as that folder's contents: a project zipped by the computer's own "Compress" opens the same way
//! as one from [`write_zip`].
//!
//! ```mermaid
//! flowchart LR
//!     storage[ProjectStorage] --> write[write_zip] --> zip[(project.zip)]
//!     zip --> read[read_zip: limits, paths, checksums] --> files[files]
//!     files --> extract[extract_zip] --> storage2[ProjectStorage]
//! ```

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::storage::ProjectStorage;

/// The largest zip read, in bytes: 64 MiB.
pub const MAX_ZIP_BYTES: usize = 64 * 1024 * 1024;

/// The most files a zip may hold.
pub const MAX_FILES: usize = 10_000;

/// The largest file in a zip, once unpacked, in bytes: 32 MiB.
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// The most bytes a zip may unpack to, all files together: 256 MiB.
pub const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

/// The signature of a local file header.
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;

/// The signature of a central directory header.
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;

/// The signature of the end of central directory record.
const END_SIGNATURE: u32 = 0x0605_4b50;

/// The size of the end of central directory record, without its comment.
const END_LEN: usize = 22;

/// The size of a central directory header, without its name, extra field, and comment.
const CENTRAL_LEN: usize = 46;

/// The size of a local file header, without its name and extra field.
const LOCAL_LEN: usize = 30;

/// The flag bit of an encrypted file.
const FLAG_ENCRYPTED: u16 = 1;

/// The flag bit that says the name is UTF-8.
const FLAG_UTF8: u16 = 1 << 11;

/// The compression method "stored": no compression.
const STORED: u16 = 0;

/// The compression method "deflate".
const DEFLATE: u16 = 8;

/// The version written as "made by": Unix (3), zip 2.0.
const MADE_BY: u16 = (3 << 8) | 20;

/// The version needed to read what [`write_zip`] writes: zip 2.0, for deflate.
const NEEDED: u16 = 20;

/// The Unix file mode written for every file: a plain file, `rw-r--r--`.
const FILE_MODE: u32 = 0o100_644;

/// The Unix file-type bits of a mode.
const MODE_TYPE: u32 = 0o170_000;

/// The Unix file type of a link.
const MODE_LINK: u32 = 0o120_000;

/// Why a zip was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    /// The bytes are not a zip, or a part of it is cut short or does not match.
    Damaged(String),
    /// The zip is valid but uses something Chassis does not read, such as encryption or ZIP64.
    Unsupported(String),
    /// The zip, a file in it, or all of them together are over a limit.
    TooLarge(String),
    /// A path leaves the project, or two files clash.
    BadPath(String),
    /// A file could not be read from or written to the storage.
    Storage(String),
}

impl fmt::Display for ArchiveError {
    /// Writes the reason in a sentence a user can read.
    ///
    /// # Arguments
    ///
    /// * `f` - Where to write.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Damaged(m) => write!(f, "the zip is damaged: {m}"),
            ArchiveError::Unsupported(m) => write!(f, "the zip cannot be read: {m}"),
            ArchiveError::TooLarge(m) => write!(f, "the zip is too large: {m}"),
            ArchiveError::BadPath(m) => {
                write!(f, "the zip has a file Chassis will not unpack: {m}")
            }
            ArchiveError::Storage(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

/// One file read from a zip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipFile {
    /// The file's path, relative to the project.
    pub path: PathBuf,
    /// Its contents.
    pub bytes: Vec<u8>,
}

/// Packs every file of a project into a zip.  Files are written in path order and compressed
/// with deflate, unless that would make them larger.
///
/// # Arguments
///
/// * `storage` - The project.
///
/// # Returns
///
/// The zip's bytes, which [`read_zip`] reads back unchanged.
///
/// # Errors
///
/// [`ArchiveError::Storage`] if a file cannot be read, and [`ArchiveError::TooLarge`] if the
/// project is over a limit that [`read_zip`] would refuse.
pub fn write_zip(storage: &dyn ProjectStorage) -> Result<Vec<u8>, ArchiveError> {
    let failed = |e: std::io::Error| ArchiveError::Storage(e.to_string());
    let paths = storage.files().map_err(failed)?;

    if paths.len() > MAX_FILES {
        return Err(ArchiveError::TooLarge(format!(
            "{} files; the most is {MAX_FILES}",
            paths.len()
        )));
    }

    let mut out = Vec::new();
    let mut central = Vec::new();
    let mut total = 0u64;

    for rel in &paths {
        let name = zip_name(rel)?;
        let bytes = storage.read(rel).map_err(failed)?;
        let (time, date) = storage
            .modified(rel)
            .map(dos_time)
            .unwrap_or((0, DOS_EPOCH_DATE));

        total += bytes.len() as u64;
        check_size(&name, bytes.len() as u64, total)?;

        let crc = crc32fast::hash(&bytes);
        let deflated = miniz_oxide::deflate::compress_to_vec(&bytes, 6);
        let (method, data) = if deflated.len() < bytes.len() {
            (DEFLATE, deflated.as_slice())
        } else {
            (STORED, bytes.as_slice())
        };
        let offset = u32_of(out.len(), "the zip")?;
        let header = Header {
            method,
            time,
            date,
            crc,
            compressed: u32_of(data.len(), &name)?,
            size: u32_of(bytes.len(), &name)?,
            name: name.as_bytes(),
        };

        header.write_local(&mut out);
        out.extend_from_slice(data);
        header.write_central(&mut central, offset);
    }

    let central_offset = u32_of(out.len(), "the zip")?;
    let central_len = u32_of(central.len(), "the zip")?;
    let count = paths.len() as u16;

    out.extend_from_slice(&central);
    put32(&mut out, END_SIGNATURE);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, count);
    put16(&mut out, count);
    put32(&mut out, central_len);
    put32(&mut out, central_offset);
    put16(&mut out, 0);

    if out.len() > MAX_ZIP_BYTES {
        return Err(ArchiveError::TooLarge(format!(
            "{} bytes; the most is {MAX_ZIP_BYTES}",
            out.len()
        )));
    }

    Ok(out)
}

/// Reads every file of a zip, checking all of it (see the [module](self) docs).
///
/// # Arguments
///
/// * `zip` - The zip's bytes.
///
/// # Returns
///
/// The files, in the zip's order; folders are not listed.
///
/// # Errors
///
/// An [`ArchiveError`] saying why the zip is refused.  Nothing is returned for a zip with any
/// fault.
pub fn read_zip(zip: &[u8]) -> Result<Vec<ZipFile>, ArchiveError> {
    if zip.len() > MAX_ZIP_BYTES {
        return Err(ArchiveError::TooLarge(format!(
            "{} bytes; the most is {MAX_ZIP_BYTES}",
            zip.len()
        )));
    }

    let end = find_end(zip)?;
    let reader = Reader(zip);

    if reader.u16(end + 4)? != 0 || reader.u16(end + 6)? != 0 {
        return Err(ArchiveError::Unsupported(
            "it is split over several disks".to_string(),
        ));
    }

    let count = reader.u16(end + 10)?;
    let central_offset = reader.u32(end + 16)?;

    if count == u16::MAX || central_offset == u32::MAX {
        return Err(ArchiveError::Unsupported("it is a ZIP64 file".to_string()));
    }

    if usize::from(count) > MAX_FILES {
        return Err(ArchiveError::TooLarge(format!(
            "{count} files; the most is {MAX_FILES}"
        )));
    }

    let mut at = central_offset as usize;
    let mut files = Vec::new();
    let mut names = BTreeSet::new();
    let mut total = 0u64;

    for _ in 0..count {
        let entry = reader.central(at)?;

        at = entry.next;

        let Some(path) = entry_path(&entry.name)? else {
            continue;
        };

        if !names.insert(path.clone()) {
            return Err(ArchiveError::BadPath(format!(
                "{} is in the zip twice",
                entry.name
            )));
        }

        total += u64::from(entry.size);
        check_size(&entry.name, u64::from(entry.size), total)?;

        files.push(ZipFile {
            bytes: reader.contents(&entry)?,
            path,
        });
    }

    check_clashes(&names)?;
    strip_folder(&mut files);

    Ok(files)
}

/// Reads a zip into a storage: every file is checked first (see [`read_zip`]), then written.
///
/// # Arguments
///
/// * `zip` - The zip's bytes.
/// * `storage` - Where the files go; files already there with the same paths are replaced.
///
/// # Returns
///
/// The number of files written.
///
/// # Errors
///
/// The errors of [`read_zip`], before anything is written, and [`ArchiveError::Storage`] if a
/// file cannot be written.
pub fn extract_zip(zip: &[u8], storage: &dyn ProjectStorage) -> Result<usize, ArchiveError> {
    let files = read_zip(zip)?;

    for file in &files {
        storage
            .write(&file.path, &file.bytes)
            .map_err(|e| ArchiveError::Storage(format!("{}: {e}", file.path.display())))?;
    }

    Ok(files.len())
}

/// Checks a file's size and the running total against the limits.
///
/// # Arguments
///
/// * `name` - The file's name in the zip.
/// * `size` - Its size unpacked.
/// * `total` - All files so far, this one included.
///
/// # Returns
///
/// `Ok(())` if both are within the limits.
///
/// # Errors
///
/// [`ArchiveError::TooLarge`] if either is over.
fn check_size(name: &str, size: u64, total: u64) -> Result<(), ArchiveError> {
    if size > MAX_FILE_BYTES {
        return Err(ArchiveError::TooLarge(format!(
            "{name} is {size} bytes; the most is {MAX_FILE_BYTES}"
        )));
    }

    if total > MAX_TOTAL_BYTES {
        return Err(ArchiveError::TooLarge(format!(
            "the files come to more than {MAX_TOTAL_BYTES} bytes"
        )));
    }

    Ok(())
}

/// Turns a size or offset into the 32 bits a zip has room for.
///
/// # Arguments
///
/// * `value` - The size or offset.
/// * `what` - What it belongs to, for the error.
///
/// # Returns
///
/// The value.
///
/// # Errors
///
/// [`ArchiveError::TooLarge`] if it needs ZIP64.
fn u32_of(value: usize, what: &str) -> Result<u32, ArchiveError> {
    u32::try_from(value).map_err(|_| ArchiveError::TooLarge(format!("{what} needs ZIP64")))
}

/// Turns a project-relative path into a zip entry name: its parts joined by `/`.
///
/// # Arguments
///
/// * `rel` - The path.
///
/// # Returns
///
/// The name.
///
/// # Errors
///
/// [`ArchiveError::BadPath`] if a part is not UTF-8 text.
fn zip_name(rel: &Path) -> Result<String, ArchiveError> {
    let parts: Option<Vec<&str>> = rel.components().map(|c| c.as_os_str().to_str()).collect();

    parts
        .map(|parts| parts.join("/"))
        .ok_or_else(|| ArchiveError::BadPath(format!("{} is not UTF-8", rel.display())))
}

/// Checks a zip entry's name and turns it into a project-relative path.
///
/// # Arguments
///
/// * `name` - The name in the zip.
///
/// # Returns
///
/// The path, or `None` for a folder entry (a name ending in `/`).
///
/// # Errors
///
/// [`ArchiveError::BadPath`] if the name leaves the project or could mean something else on
/// another system.
fn entry_path(name: &str) -> Result<Option<PathBuf>, ArchiveError> {
    let refuse = |why: &str| Err(ArchiveError::BadPath(format!("{name:?} {why}")));

    if name.is_empty() {
        return refuse("has no name");
    }

    if name.starts_with('/') {
        return refuse("starts at the root of the disk");
    }

    if name.contains('\\') || name.contains('\0') || name.contains(':') {
        return refuse("has a \\, :, or NUL in it");
    }

    let trimmed = name.strip_suffix('/');
    let parts: Vec<&str> = trimmed.unwrap_or(name).split('/').collect();

    if parts
        .iter()
        .any(|p| p.is_empty() || *p == "." || *p == "..")
    {
        return refuse("leaves the project, or has an empty, . or .. part");
    }

    Ok(trimmed.is_none().then(|| parts.iter().collect()))
}

/// Checks that no file is where another needs a folder, such as `src` and `src/main.rs`.
///
/// # Arguments
///
/// * `paths` - Every file's path.
///
/// # Returns
///
/// `Ok(())` if none clash.
///
/// # Errors
///
/// [`ArchiveError::BadPath`] naming the first clash.
fn check_clashes(paths: &BTreeSet<PathBuf>) -> Result<(), ArchiveError> {
    for path in paths {
        if let Some(folder) = path.ancestors().skip(1).find(|a| paths.contains(*a)) {
            return Err(ArchiveError::BadPath(format!(
                "{} is a file, and a folder for {}",
                folder.display(),
                path.display()
            )));
        }
    }

    Ok(())
}

/// Takes away a folder that holds every file and the project's `Cargo.toml`: such a zip was
/// made from the project's folder.
///
/// # Arguments
///
/// * `files` - The files read.
fn strip_folder(files: &mut [ZipFile]) {
    let first = |path: &Path| path.components().next().map(|c| c.as_os_str().to_owned());
    let Some(top) = files.first().and_then(|f| first(&f.path)) else {
        return;
    };
    let shared = files
        .iter()
        .all(|f| f.path.components().count() > 1 && first(&f.path).as_ref() == Some(&top));
    let manifest = Path::new(&top).join("Cargo.toml");

    if !shared || !files.iter().any(|f| f.path == manifest) {
        return;
    }

    for file in files.iter_mut() {
        file.path = file
            .path
            .strip_prefix(&top)
            .unwrap_or(&file.path)
            .to_path_buf();
    }
}

/// Finds the end of central directory record.
///
/// # Arguments
///
/// * `zip` - The zip's bytes.
///
/// # Returns
///
/// The record's offset.
///
/// # Errors
///
/// [`ArchiveError::Damaged`] if there is none.
fn find_end(zip: &[u8]) -> Result<usize, ArchiveError> {
    let not_zip = || ArchiveError::Damaged("it is not a zip file".to_string());
    let last = zip.len().checked_sub(END_LEN).ok_or_else(not_zip)?;
    // The record may be followed by a comment of up to 65,535 bytes.
    let first = last.saturating_sub(usize::from(u16::MAX));

    (first..=last)
        .rev()
        .find(|&at| zip[at..at + 4] == END_SIGNATURE.to_le_bytes())
        .ok_or_else(not_zip)
}

/// One file as the central directory describes it.
struct CentralEntry {
    /// The file's name.
    name: String,
    /// The compression method.
    method: u16,
    /// The CRC-32 of the unpacked file.
    crc: u32,
    /// The packed size.
    compressed: u32,
    /// The unpacked size.
    size: u32,
    /// Where its local header is.
    local: usize,
    /// Where the next central directory header is.
    next: usize,
}

/// Reads little-endian numbers from a zip, refusing anything past its end.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    /// Takes a slice of the zip.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it starts.
    /// * `len` - Its length.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Damaged`] if it runs past the end.
    fn bytes(&self, at: usize, len: usize) -> Result<&[u8], ArchiveError> {
        at.checked_add(len)
            .and_then(|end| self.0.get(at..end))
            .ok_or_else(|| ArchiveError::Damaged("it is cut short".to_string()))
    }

    /// Reads a 16-bit number.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it is.
    ///
    /// # Returns
    ///
    /// The number.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Damaged`] if it runs past the end.
    fn u16(&self, at: usize) -> Result<u16, ArchiveError> {
        let b = self.bytes(at, 2)?;

        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Reads a 32-bit number.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it is.
    ///
    /// # Returns
    ///
    /// The number.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Damaged`] if it runs past the end.
    fn u32(&self, at: usize) -> Result<u32, ArchiveError> {
        let b = self.bytes(at, 4)?;

        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Reads a central directory header.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it is.
    ///
    /// # Returns
    ///
    /// The entry.
    ///
    /// # Errors
    ///
    /// [`ArchiveError`] if it is damaged, or describes an encrypted file, a link, ZIP64, or an
    /// unsupported compression.
    fn central(&self, at: usize) -> Result<CentralEntry, ArchiveError> {
        if self.u32(at)? != CENTRAL_SIGNATURE {
            return Err(ArchiveError::Damaged(
                "its file list is damaged".to_string(),
            ));
        }

        let made_by = self.u16(at + 4)?;
        let flags = self.u16(at + 8)?;
        let method = self.u16(at + 10)?;
        let crc = self.u32(at + 16)?;
        let compressed = self.u32(at + 20)?;
        let size = self.u32(at + 24)?;
        let name_len = usize::from(self.u16(at + 28)?);
        let extra_len = usize::from(self.u16(at + 30)?);
        let comment_len = usize::from(self.u16(at + 32)?);
        let mode = self.u32(at + 38)? >> 16;
        let local = self.u32(at + 42)?;
        let name = std::str::from_utf8(self.bytes(at + CENTRAL_LEN, name_len)?)
            .map_err(|_| ArchiveError::BadPath("a file name is not UTF-8".to_string()))?
            .to_string();
        let unsupported = |why: &str| Err(ArchiveError::Unsupported(format!("{name} {why}")));

        if flags & FLAG_ENCRYPTED != 0 {
            return unsupported("is encrypted");
        }

        if compressed == u32::MAX || size == u32::MAX || local == u32::MAX {
            return unsupported("needs ZIP64");
        }

        if method != STORED && method != DEFLATE {
            return unsupported("is compressed with a method other than deflate");
        }

        // A Unix link: unpacked, it could point anywhere.
        if made_by >> 8 == 3 && mode & MODE_TYPE == MODE_LINK {
            return unsupported("is a link");
        }

        Ok(CentralEntry {
            name,
            method,
            crc,
            compressed,
            size,
            local: local as usize,
            next: at + CENTRAL_LEN + name_len + extra_len + comment_len,
        })
    }

    /// Unpacks a file and checks its size and checksum.
    ///
    /// # Arguments
    ///
    /// * `entry` - The file, as the central directory describes it.
    ///
    /// # Returns
    ///
    /// The file's bytes.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Damaged`] if the data is cut short, does not unpack, or does not match.
    fn contents(&self, entry: &CentralEntry) -> Result<Vec<u8>, ArchiveError> {
        let damaged = |why: &str| ArchiveError::Damaged(format!("{} {why}", entry.name));

        if self.u32(entry.local)? != LOCAL_SIGNATURE {
            return Err(damaged("has no local header"));
        }

        let name_len = usize::from(self.u16(entry.local + 26)?);
        let extra_len = usize::from(self.u16(entry.local + 28)?);
        let data = self.bytes(
            entry.local + LOCAL_LEN + name_len + extra_len,
            entry.compressed as usize,
        )?;
        let bytes = match entry.method {
            STORED => data.to_vec(),
            // Never unpack more than the zip says: a small file cannot grow into a huge one.
            _ => miniz_oxide::inflate::decompress_to_vec_with_limit(data, entry.size as usize)
                .map_err(|_| damaged("does not unpack, or is larger than the zip says"))?,
        };

        if bytes.len() != entry.size as usize {
            return Err(damaged("is not the size the zip says"));
        }

        if crc32fast::hash(&bytes) != entry.crc {
            return Err(damaged("does not match its checksum"));
        }

        Ok(bytes)
    }
}

/// The fields a local and a central header share.
struct Header<'a> {
    /// The compression method.
    method: u16,
    /// The MS-DOS time.
    time: u16,
    /// The MS-DOS date.
    date: u16,
    /// The CRC-32 of the unpacked file.
    crc: u32,
    /// The packed size.
    compressed: u32,
    /// The unpacked size.
    size: u32,
    /// The name, as UTF-8.
    name: &'a [u8],
}

impl Header<'_> {
    /// Writes the fields from the method to the extra field's length, which both headers share.
    ///
    /// # Arguments
    ///
    /// * `out` - Where to write.
    fn write_common(&self, out: &mut Vec<u8>) {
        put16(out, FLAG_UTF8);
        put16(out, self.method);
        put16(out, self.time);
        put16(out, self.date);
        put32(out, self.crc);
        put32(out, self.compressed);
        put32(out, self.size);
        put16(out, self.name.len() as u16);
        put16(out, 0);
    }

    /// Writes the local header, before the file's data.
    ///
    /// # Arguments
    ///
    /// * `out` - Where to write.
    fn write_local(&self, out: &mut Vec<u8>) {
        put32(out, LOCAL_SIGNATURE);
        put16(out, NEEDED);
        self.write_common(out);
        out.extend_from_slice(self.name);
    }

    /// Writes the central directory header.
    ///
    /// # Arguments
    ///
    /// * `out` - Where to write.
    /// * `offset` - Where the local header is.
    fn write_central(&self, out: &mut Vec<u8>, offset: u32) {
        put32(out, CENTRAL_SIGNATURE);
        put16(out, MADE_BY);
        put16(out, NEEDED);
        self.write_common(out);
        put16(out, 0);
        put16(out, 0);
        put16(out, 0);
        put32(out, FILE_MODE << 16);
        put32(out, offset);
        out.extend_from_slice(self.name);
    }
}

/// Appends a little-endian 16-bit number.
///
/// # Arguments
///
/// * `out` - Where to write.
/// * `value` - The number.
fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Appends a little-endian 32-bit number.
///
/// # Arguments
///
/// * `out` - Where to write.
/// * `value` - The number.
fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// The MS-DOS date of 1 January 1980, the earliest a zip can hold.
const DOS_EPOCH_DATE: u16 = (1 << 5) | 1;

/// Turns a time into the MS-DOS time and date a zip holds, in UTC, to two seconds.
///
/// # Arguments
///
/// * `time` - The time.
///
/// # Returns
///
/// `(time, date)`; times before 1980 or after 2107 are clamped to those years.
fn dos_time(time: SystemTime) -> (u16, u16) {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_date(days);

    if year < 1980 {
        return (0, DOS_EPOCH_DATE);
    }

    if year > 2107 {
        return (0xBF7D, 0xFF9F);
    }

    let time = ((rest / 3600) << 11) | (((rest % 3600) / 60) << 5) | ((rest % 60) / 2);
    let date = (((year - 1980) as u64) << 9) | (u64::from(month) << 5) | u64::from(day);

    (time as u16, date as u16)
}

/// Turns days since 1 January 1970 into a calendar date (proleptic Gregorian).
///
/// # Arguments
///
/// * `days` - Days since 1970-01-01.
///
/// # Returns
///
/// `(year, month, day)`, with months and days counted from 1.
pub(crate) fn civil_date(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's days-to-civil algorithm, with eras of 400 years from 0000-03-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);

    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_follow_the_calendar() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(10_957), (2000, 1, 1));
        assert_eq!(civil_date(11_016), (2000, 2, 29));
        assert_eq!(civil_date(20_454), (2026, 1, 1));
    }

    #[test]
    fn dos_times_hold_the_date_and_time() {
        // 2026-12-22 13:45:30 UTC.
        let time = UNIX_EPOCH + std::time::Duration::from_secs(1_797_947_130);

        assert_eq!(
            dos_time(time),
            ((13 << 11) | (45 << 5) | 15, (46 << 9) | (12 << 5) | 22)
        );
        assert_eq!(dos_time(UNIX_EPOCH), (0, DOS_EPOCH_DATE));
    }

    #[test]
    fn names_that_leave_the_project_are_refused() {
        for name in [
            "../x",
            "a/../../x",
            "/etc/passwd",
            "C:/x",
            "a\\..\\x",
            "a//b",
            "./a",
            "",
        ] {
            assert!(entry_path(name).is_err(), "{name}");
        }

        assert_eq!(entry_path("src/").unwrap(), None);
        assert_eq!(
            entry_path("src/main.rs").unwrap(),
            Some(PathBuf::from("src/main.rs"))
        );
    }
}
