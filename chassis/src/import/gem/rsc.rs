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

//! # The bytes of a resource file
//!
//! A `.rsc` file starts with 18 words: a version, the offsets of its tables, how many entries each
//! has, and the file's size.  Atari GEM writes them big-endian, PC GEM little-endian; the order in
//! which the offsets and counts fit the file is the file's.  Every read is checked against the
//! file's end, since the file is untrusted.

use crate::import::ImportError;

/// The size of the header, in bytes.
const HEADER: usize = 36;

/// The size of one object, in bytes.
pub(super) const OBJECT: usize = 24;

/// One object of a tree.
#[derive(Debug, Clone, Copy)]
pub(super) struct Object {
    /// The next sibling, or the parent after the last one; `-1` for a root.
    pub next: i16,
    /// The first child; `-1` for none.
    pub head: i16,
    /// The type, in the low byte, and the extended type, in the high byte.
    pub kind: u16,
    /// The flags, such as `DEFAULT`.
    pub flags: u16,
    /// The state, such as `SELECTED`.
    pub state: u16,
    /// What it shows: a color word, or an offset into the file.
    pub spec: u32,
    /// The left edge, as a character position.
    pub x: u16,
    /// The top edge, as a character position.
    pub y: u16,
    /// The width, as a character position.
    pub width: u16,
    /// The height, as a character position.
    pub height: u16,
}

/// A resource file.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rsc<'a> {
    /// The bytes.
    bytes: &'a [u8],
    /// Whether words are stored with the low byte first.
    pub little: bool,
    /// The header's words.
    header: [u16; 18],
}

/// Returns why a file is damaged.
///
/// # Arguments
///
/// * `what` - What is wrong.
///
/// # Returns
///
/// The error.
pub(super) fn damaged(what: &str) -> ImportError {
    ImportError(format!("it is damaged: {what}"))
}

impl<'a> Rsc<'a> {
    /// Reads the header, in whichever byte order fits.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file.
    ///
    /// # Returns
    ///
    /// The file.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is no resource file in either byte order, or is in the extended
    /// format for files over 64 KB.
    pub(super) fn new(bytes: &'a [u8]) -> Result<Self, ImportError> {
        if bytes.len() < HEADER {
            return Err(ImportError("it is no GEM resource file".to_string()));
        }

        if bytes.starts_with(&[0, 3]) || bytes.starts_with(&[3, 0]) {
            return Err(ImportError(
                "it is in the extended format for files over 64 KB, which Chassis does not read"
                    .to_string(),
            ));
        }

        // The order in which the header fits the file; the size it gives settles a tie.
        [false, true]
            .into_iter()
            .filter_map(|little| {
                let mut header = [0; 18];

                for (at, word) in header.iter_mut().enumerate() {
                    let pair = [bytes[at * 2], bytes[at * 2 + 1]];

                    *word = if little {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    };
                }

                let rsc = Rsc {
                    bytes,
                    little,
                    header,
                };

                rsc.fits().then_some(rsc)
            })
            .max_by_key(|rsc| (usize::from(rsc.header[17]) == bytes.len(), !rsc.little))
            .ok_or_else(|| ImportError("it is no GEM resource file, or is damaged".to_string()))
    }

    /// Returns whether the header's version, offsets, and counts fit the file.
    ///
    /// # Returns
    ///
    /// Whether they do.
    fn fits(&self) -> bool {
        let h = |at: usize| usize::from(self.header[at]);
        let within = |offset: usize, count: usize, size: usize| {
            count == 0 || (offset >= HEADER && offset + count * size <= self.bytes.len())
        };

        matches!(self.header[0], 0 | 1 | 4 | 5)
            && h(17) >= HEADER
            && h(17) <= self.bytes.len()
            && within(h(1), h(10), OBJECT)
            && within(h(9), h(11), 4)
            && within(h(5), h(15), 4)
            && within(h(8), h(16), 4)
    }

    /// Returns the number of objects.
    ///
    /// # Returns
    ///
    /// The number.
    pub(super) fn objects(&self) -> usize {
        usize::from(self.header[10])
    }

    /// Returns the number of trees.
    ///
    /// # Returns
    ///
    /// The number.
    pub(super) fn trees(&self) -> usize {
        usize::from(self.header[11])
    }

    /// Returns the number of free strings.
    ///
    /// # Returns
    ///
    /// The number.
    pub(super) fn strings(&self) -> usize {
        usize::from(self.header[15])
    }

    /// Returns the number of free images.
    ///
    /// # Returns
    ///
    /// The number.
    pub(super) fn images(&self) -> usize {
        usize::from(self.header[16])
    }

    /// Returns some bytes of the file.
    ///
    /// # Arguments
    ///
    /// * `at` - Where they start.
    /// * `length` - How many there are.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they pass the end of the file.
    pub(super) fn slice(&self, at: usize, length: usize) -> Result<&'a [u8], ImportError> {
        at.checked_add(length)
            .and_then(|end| self.bytes.get(at..end))
            .ok_or_else(|| damaged("something in it is past its end"))
    }

    /// Returns a word.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it starts.
    ///
    /// # Returns
    ///
    /// The word.
    ///
    /// # Errors
    ///
    /// The errors of [`slice`](Self::slice).
    pub(super) fn word(&self, at: usize) -> Result<u16, ImportError> {
        let pair = self.slice(at, 2)?;
        let pair = [pair[0], pair[1]];

        Ok(if self.little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    }

    /// Returns a long word.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it starts.
    ///
    /// # Returns
    ///
    /// The long word.
    ///
    /// # Errors
    ///
    /// The errors of [`slice`](Self::slice).
    pub(super) fn long(&self, at: usize) -> Result<u32, ImportError> {
        let first = u32::from(self.word(at)?);
        let second = u32::from(self.word(at.saturating_add(2))?);

        Ok(if self.little {
            second << 16 | first
        } else {
            first << 16 | second
        })
    }

    /// Returns the bytes of a string, up to its zero byte.
    ///
    /// # Arguments
    ///
    /// * `at` - Where it starts.
    /// * `most` - The most bytes read.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it starts past the end of the file.
    pub(super) fn string(&self, at: u32, most: usize) -> Result<&'a [u8], ImportError> {
        let rest = self
            .bytes
            .get(at as usize..)
            .ok_or_else(|| damaged("a text in it is past its end"))?;
        let length = rest.iter().take(most).take_while(|b| **b != 0).count();

        Ok(&rest[..length])
    }

    /// Returns an object.
    ///
    /// # Arguments
    ///
    /// * `index` - Its number among all objects.
    ///
    /// # Returns
    ///
    /// The object.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the file has no such object.
    pub(super) fn object(&self, index: usize) -> Result<Object, ImportError> {
        if index >= self.objects() {
            return Err(damaged("a tree names an object that is not there"));
        }

        let at = usize::from(self.header[1]) + index * OBJECT;

        Ok(Object {
            next: self.word(at)? as i16,
            head: self.word(at + 2)? as i16,
            kind: self.word(at + 6)?,
            flags: self.word(at + 8)?,
            state: self.word(at + 10)?,
            spec: self.long(at + 12)?,
            x: self.word(at + 16)?,
            y: self.word(at + 18)?,
            width: self.word(at + 20)?,
            height: self.word(at + 22)?,
        })
    }

    /// Returns the number of a tree's root among all objects.
    ///
    /// # Arguments
    ///
    /// * `tree` - The tree.
    ///
    /// # Returns
    ///
    /// The number.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the tree index does not point at an object.
    pub(super) fn root(&self, tree: usize) -> Result<usize, ImportError> {
        let offset = self.long(usize::from(self.header[9]) + tree * 4)? as usize;

        offset
            .checked_sub(usize::from(self.header[1]))
            .filter(|from| from % OBJECT == 0 && from / OBJECT < self.objects())
            .map(|from| from / OBJECT)
            .ok_or_else(|| damaged("a tree starts where there is no object"))
    }

    /// Returns where a free string is.
    ///
    /// # Arguments
    ///
    /// * `index` - The string.
    ///
    /// # Returns
    ///
    /// Its offset.
    ///
    /// # Errors
    ///
    /// The errors of [`slice`](Self::slice).
    pub(super) fn free_string(&self, index: usize) -> Result<u32, ImportError> {
        self.long(usize::from(self.header[5]) + index * 4)
    }

    /// Returns where a free image's block is.
    ///
    /// # Arguments
    ///
    /// * `index` - The image.
    ///
    /// # Returns
    ///
    /// The offset of its `BITBLK`.
    ///
    /// # Errors
    ///
    /// The errors of [`slice`](Self::slice).
    pub(super) fn free_image(&self, index: usize) -> Result<u32, ImportError> {
        self.long(usize::from(self.header[8]) + index * 4)
    }
}
