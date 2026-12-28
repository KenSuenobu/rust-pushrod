// Hex View: byte sources and the page cache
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

//! Where a hex view's bytes come from: a [`ByteSource`], read a page at a time through a small
//! cache, so that a file of any size is never read whole.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// The size of a page read from a source, in bytes.
pub(crate) const PAGE: usize = 64 * 1024;

/// How many pages the cache keeps: 2 MiB.
const PAGES_KEPT: usize = 32;

/// The bytes a hex view shows, before any edits: memory, a file, a device, or a remote session.
///
/// The view asks only for the bytes it draws or searches, a page of 64 KiB at a time, and keeps
/// the last 32 pages, so a source as large as a disk image can be shown and scrolled smoothly.
/// Edits never write to the source: they are kept by the view, and read back with
/// `HexView::read`.
///
/// `Vec<u8>` is a source, and [`FileSource`] reads a file.  Implement it for anything else that
/// can read bytes at an offset.
pub trait ByteSource: fmt::Debug {
    /// Returns how many bytes the source has.
    ///
    /// # Returns
    ///
    /// The length, which must not change while a view shows the source.
    fn len(&self) -> u64;

    /// Returns whether the source has no bytes.
    ///
    /// # Returns
    ///
    /// `true` if [`ByteSource::len`] is 0.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads bytes from an offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where to start, from the first byte.
    /// * `buf` - Filled from its start.
    ///
    /// # Returns
    ///
    /// How many bytes were read: fewer than `buf` holds only at the end of the source, or when
    /// it could not be read, in which case the view shows the missing bytes as blanks.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize;
}

impl ByteSource for Vec<u8> {
    /// Returns how many bytes the vector holds.
    ///
    /// # Returns
    ///
    /// The vector's length.
    fn len(&self) -> u64 {
        self.as_slice().len() as u64
    }

    /// Copies bytes out of the vector.
    ///
    /// # Arguments
    ///
    /// * `offset` - The first byte to copy.
    /// * `buf` - Filled from its start.
    ///
    /// # Returns
    ///
    /// How many bytes were copied.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
        let Ok(start) = usize::try_from(offset) else {
            return 0;
        };
        let Some(rest) = self.get(start..) else {
            return 0;
        };
        let count = rest.len().min(buf.len());

        buf[..count].copy_from_slice(&rest[..count]);
        count
    }
}

/// A file shown by a hex view, read only where the view looks.  Opening it reads nothing; the
/// file is never written.
#[derive(Debug)]
pub struct FileSource {
    /// The open file.
    file: File,
    /// Its length when it was opened.
    len: u64,
}

impl FileSource {
    /// Opens a file for reading.
    ///
    /// # Arguments
    ///
    /// * `path` - The file.
    ///
    /// # Returns
    ///
    /// The source.
    ///
    /// # Errors
    ///
    /// The error from opening the file or reading its length.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();

        Ok(Self { file, len })
    }
}

impl ByteSource for FileSource {
    /// Returns the file's length when it was opened.
    ///
    /// # Returns
    ///
    /// The length, in bytes.
    fn len(&self) -> u64 {
        self.len
    }

    /// Reads bytes from the file.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where to start.
    /// * `buf` - Filled from its start.
    ///
    /// # Returns
    ///
    /// How many bytes were read; fewer at the end of the file or after a read error.
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
        if self.file.seek(SeekFrom::Start(offset)).is_err() {
            return 0;
        }

        let mut filled = 0;

        while filled < buf.len() {
            match self.file.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(count) => filled += count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }

        filled
    }
}

/// A page read from the source.
#[derive(Debug)]
struct Page {
    /// The page's number: its offset divided by [`PAGE`].
    number: u64,
    /// Its bytes; fewer than [`PAGE`] at the end of the source.
    bytes: Vec<u8>,
    /// When it was last used, by the cache's clock.
    used: u64,
}

/// A source with the pages read from it last.
#[derive(Debug)]
pub(crate) struct PagedSource {
    /// The source.
    source: Box<dyn ByteSource>,
    /// Its length, read once.
    len: u64,
    /// The pages kept, at most [`PAGES_KEPT`].
    pages: Vec<Page>,
    /// Counts uses, to find the page used longest ago.
    clock: u64,
    /// How many pages were read from the source since it was set.
    reads: u64,
}

impl PagedSource {
    /// Wraps a source.
    ///
    /// # Arguments
    ///
    /// * `source` - The source.
    ///
    /// # Returns
    ///
    /// The source, with nothing read yet.
    pub(crate) fn new(source: Box<dyn ByteSource>) -> Self {
        Self {
            len: source.len(),
            source,
            pages: Vec::new(),
            clock: 0,
            reads: 0,
        }
    }

    /// Returns the source's length.
    ///
    /// # Returns
    ///
    /// The length, in bytes.
    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    /// Returns how many pages were read from the source.
    ///
    /// # Returns
    ///
    /// The count since the source was set.
    #[cfg(test)]
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    /// Copies bytes of the source, reading the pages that hold them if they are not kept.
    ///
    /// # Arguments
    ///
    /// * `offset` - The first byte.
    /// * `buf` - Filled from its start.
    ///
    /// # Returns
    ///
    /// How many bytes were copied: fewer than `buf` holds at the end of the source or where a
    /// page could not be read in full.
    pub(crate) fn read(&mut self, offset: u64, buf: &mut [u8]) -> usize {
        let mut filled = 0;

        while filled < buf.len() {
            let at = offset + filled as u64;

            if at >= self.len {
                break;
            }

            let number = at / PAGE as u64;
            let skip = (at % PAGE as u64) as usize;
            let page = self.page(number);
            let Some(bytes) = page.get(skip..) else {
                break;
            };
            let count = bytes.len().min(buf.len() - filled);

            if count == 0 {
                break;
            }

            buf[filled..filled + count].copy_from_slice(&bytes[..count]);
            filled += count;
        }

        filled
    }

    /// Returns a page, reading it if it is not kept and dropping the page used longest ago
    /// when the cache is full.
    ///
    /// # Arguments
    ///
    /// * `number` - The page's number.
    ///
    /// # Returns
    ///
    /// The page's bytes.
    fn page(&mut self, number: u64) -> &[u8] {
        self.clock += 1;

        let index = match self.pages.iter().position(|page| page.number == number) {
            Some(index) => index,
            None => {
                let start = number * PAGE as u64;
                let size = (self.len - start).min(PAGE as u64) as usize;
                let mut bytes = vec![0; size];
                let read = self.source.read_at(start, &mut bytes);

                bytes.truncate(read);
                self.reads += 1;

                let page = Page {
                    number,
                    bytes,
                    used: 0,
                };

                if self.pages.len() < PAGES_KEPT {
                    self.pages.push(page);
                    self.pages.len() - 1
                } else {
                    let oldest = self
                        .pages
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, page)| page.used)
                        .map_or(0, |(index, _)| index);

                    self.pages[oldest] = page;
                    oldest
                }
            }
        };

        self.pages[index].used = self.clock;
        &self.pages[index].bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source of any length whose bytes are their offset's low byte.
    #[derive(Debug)]
    struct Counting(u64);

    impl ByteSource for Counting {
        /// Returns the source's length.
        ///
        /// # Returns
        ///
        /// The length, in bytes.
        fn len(&self) -> u64 {
            self.0
        }

        /// Makes up the bytes asked for.
        ///
        /// # Arguments
        ///
        /// * `offset` - The first byte.
        /// * `buf` - Filled from its start.
        ///
        /// # Returns
        ///
        /// How many bytes were made up.
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
            let count = (self.0.saturating_sub(offset)).min(buf.len() as u64) as usize;

            for (n, byte) in buf[..count].iter_mut().enumerate() {
                *byte = (offset + n as u64) as u8;
            }

            count
        }
    }

    #[test]
    fn a_vector_reads_what_it_holds() {
        let mut bytes = vec![1, 2, 3];
        let mut buf = [0; 4];

        assert_eq!(bytes.read_at(1, &mut buf), 2);
        assert_eq!(&buf[..2], &[2, 3]);
        assert_eq!(bytes.read_at(3, &mut buf), 0);
        assert_eq!(bytes.read_at(u64::MAX, &mut buf), 0);
        assert!(!ByteSource::is_empty(&bytes));
    }

    #[test]
    fn reads_go_through_kept_pages() {
        let mut paged = PagedSource::new(Box::new(Counting(1 << 30)));
        let mut buf = [0; 32];

        // Across the end of the first page.
        assert_eq!(paged.read(PAGE as u64 - 16, &mut buf), 32);
        assert_eq!(buf[15], 0xFF);
        assert_eq!(buf[16], 0x00);
        assert_eq!(paged.reads(), 2);

        // Kept: nothing is read again.
        paged.read(0, &mut buf);
        assert_eq!(paged.reads(), 2);

        // The end of a gigabyte: one page.
        assert_eq!(paged.read((1 << 30) - 8, &mut buf), 8);
        assert_eq!(paged.reads(), 3);

        // The cache holds at most its pages, and drops the one used longest ago.
        for number in 0..(PAGES_KEPT as u64 + 4) {
            paged.read(number * PAGE as u64, &mut buf[..1]);
        }

        assert_eq!(paged.pages.len(), PAGES_KEPT);
    }

    #[test]
    fn a_file_is_read_where_it_is_asked() {
        let path = std::env::temp_dir().join(format!("pushrod-hex-{}.bin", std::process::id()));

        std::fs::write(&path, b"0123456789").unwrap();

        let mut file = FileSource::open(&path).unwrap();
        let mut buf = [0; 4];

        assert_eq!(file.len(), 10);
        assert_eq!(file.read_at(8, &mut buf), 2);
        assert_eq!(&buf[..2], b"89");

        std::fs::remove_file(&path).unwrap();
        assert!(FileSource::open(&path).is_err());
    }
}
