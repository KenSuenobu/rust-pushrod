// Hex View: the edited bytes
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

//! The bytes a hex view shows: its source with the edits made on it, kept as a piece table so
//! that an edit costs the same in a gigabyte as in a kilobyte, with undo and redo.
//!
//! The data is a list of pieces, each a run of bytes either from the source or from the bytes
//! typed since.  An edit splits the pieces around it and puts a new one between; the source is
//! never copied, and never written.

use std::cell::RefCell;

use super::source::{ByteSource, PagedSource};

/// Where a piece's bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// In the source.
    Source,
    /// In the bytes typed since the data was set.
    Added,
}

/// A run of bytes of the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    /// Where its bytes are.
    from: Origin,
    /// Its first byte, in the source or in the added bytes.
    start: u64,
    /// How many bytes it has; never 0.
    len: u64,
}

/// One undo step: bytes replaced at an offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edit {
    /// Where the bytes were replaced.
    pub(crate) offset: u64,
    /// The bytes that were there.
    pub(crate) removed: Vec<u8>,
    /// The bytes put there.
    pub(crate) inserted: Vec<u8>,
}

/// The data of a hex view: the source and the edits on it.
#[derive(Debug)]
pub(crate) struct Buffer {
    /// The source, read a page at a time.
    source: RefCell<PagedSource>,
    /// Every byte typed or pasted since the data was set.
    added: Vec<u8>,
    /// The data, as runs of bytes in order.
    pieces: Vec<Piece>,
    /// The offset in the data of each piece's first byte.
    starts: Vec<u64>,
    /// The data's length.
    len: u64,
    /// The edits that can be undone, the last one last.
    undo: Vec<Edit>,
    /// The edits that were undone and can be redone, the last one undone last.
    redo: Vec<Edit>,
}

impl Buffer {
    /// Makes the data of a source, with no edits.
    ///
    /// # Arguments
    ///
    /// * `source` - The source.
    ///
    /// # Returns
    ///
    /// The data.
    pub(crate) fn new(source: Box<dyn ByteSource>) -> Self {
        let source = PagedSource::new(source);
        let len = source.len();
        let pieces = if len == 0 {
            Vec::new()
        } else {
            vec![Piece {
                from: Origin::Source,
                start: 0,
                len,
            }]
        };

        Self {
            source: RefCell::new(source),
            added: Vec::new(),
            starts: if len == 0 { Vec::new() } else { vec![0] },
            pieces,
            len,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Returns the data's length.
    ///
    /// # Returns
    ///
    /// The length, in bytes, with the edits.
    pub(crate) fn len(&self) -> u64 {
        self.len
    }

    /// Returns how many pages were read from the source.
    ///
    /// # Returns
    ///
    /// The count since the data was set.
    #[cfg(test)]
    pub(crate) fn pages_read(&self) -> u64 {
        self.source.borrow().reads()
    }

    /// Copies bytes of the data.
    ///
    /// # Arguments
    ///
    /// * `offset` - The first byte.
    /// * `buf` - Filled from its start.
    /// * `changed` - If given, as long as `buf`: each is set to whether its byte was typed or
    ///   pasted since the data was set.
    ///
    /// # Returns
    ///
    /// How many bytes were copied: fewer than `buf` holds at the end of the data, or where the
    /// source could not be read.
    pub(crate) fn read(
        &self,
        offset: u64,
        buf: &mut [u8],
        mut changed: Option<&mut [bool]>,
    ) -> usize {
        if offset >= self.len || buf.is_empty() {
            return 0;
        }

        let mut index = self.starts.partition_point(|&start| start <= offset) - 1;
        let mut filled = 0;

        while filled < buf.len() && index < self.pieces.len() {
            let piece = self.pieces[index];
            let at = offset + filled as u64;
            let skip = at - self.starts[index];
            let count = ((piece.len - skip) as usize).min(buf.len() - filled);
            let target = &mut buf[filled..filled + count];
            let got = match piece.from {
                Origin::Source => self.source.borrow_mut().read(piece.start + skip, target),
                Origin::Added => {
                    let first = (piece.start + skip) as usize;

                    target.copy_from_slice(&self.added[first..first + count]);
                    count
                }
            };

            if let Some(marks) = changed.as_deref_mut() {
                marks[filled..filled + got].fill(piece.from == Origin::Added);
            }

            filled += got;

            if got < count {
                break;
            }

            index += 1;
        }

        filled
    }

    /// Reads a range of the data into a new vector.
    ///
    /// # Arguments
    ///
    /// * `offset` - The first byte.
    /// * `count` - How many bytes.
    ///
    /// # Returns
    ///
    /// The bytes; fewer at the end of the data.
    pub(crate) fn bytes(&self, offset: u64, count: u64) -> Vec<u8> {
        let count = count.min(self.len.saturating_sub(offset)) as usize;
        let mut bytes = vec![0; count];
        let read = self.read(offset, &mut bytes, None);

        bytes.truncate(read);
        bytes
    }

    /// Replaces bytes, as one undo step, and forgets what was undone.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where; at most the data's length.
    /// * `remove` - How many bytes to remove there; fewer are removed at the end of the data.
    /// * `insert` - The bytes put in their place.
    /// * `merge` - `true` to fold this edit into the last undo step when it replaces exactly
    ///   the bytes that step put at the same offset, as typing a byte's second hex digit does.
    pub(crate) fn edit(&mut self, offset: u64, remove: u64, insert: &[u8], merge: bool) {
        let remove = remove.min(self.len.saturating_sub(offset));

        if remove == 0 && insert.is_empty() {
            return;
        }

        let removed = self.replace(offset, remove, insert);

        self.redo.clear();

        match self.undo.last_mut() {
            Some(last)
                if merge && last.offset == offset && last.inserted.len() as u64 == remove =>
            {
                last.inserted = insert.to_vec();
            }
            _ => self.undo.push(Edit {
                offset,
                removed,
                inserted: insert.to_vec(),
            }),
        }
    }

    /// Undoes the last edit.
    ///
    /// # Returns
    ///
    /// The edit undone, or `None` if there is none.
    pub(crate) fn undo(&mut self) -> Option<&Edit> {
        let edit = self.undo.pop()?;

        self.replace(edit.offset, edit.inserted.len() as u64, &edit.removed);
        self.redo.push(edit);
        self.redo.last()
    }

    /// Makes again the last edit undone.
    ///
    /// # Returns
    ///
    /// The edit made again, or `None` if there is none.
    pub(crate) fn redo(&mut self) -> Option<&Edit> {
        let edit = self.redo.pop()?;

        self.replace(edit.offset, edit.removed.len() as u64, &edit.inserted);
        self.undo.push(edit);
        self.undo.last()
    }

    /// Returns whether there is an edit to undo.
    ///
    /// # Returns
    ///
    /// `true` if [`Buffer::undo`] would change the data.
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns whether there is an undone edit to make again.
    ///
    /// # Returns
    ///
    /// `true` if [`Buffer::redo`] would change the data.
    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Replaces bytes, without recording an undo step.
    ///
    /// # Arguments
    ///
    /// * `offset` - Where; at most the data's length.
    /// * `remove` - How many bytes to remove; at most the bytes after `offset`.
    /// * `insert` - The bytes put in their place.
    ///
    /// # Returns
    ///
    /// The bytes removed.
    fn replace(&mut self, offset: u64, remove: u64, insert: &[u8]) -> Vec<u8> {
        let removed = self.bytes(offset, remove);
        let end = offset + remove;
        let mut pieces = Vec::with_capacity(self.pieces.len() + 2);
        let mut placed = false;
        let added = Piece {
            from: Origin::Added,
            start: self.added.len() as u64,
            len: insert.len() as u64,
        };

        self.added.extend_from_slice(insert);

        for (piece, &start) in self.pieces.iter().zip(&self.starts) {
            let stop = start + piece.len;

            // The part before the edit.
            if start < offset {
                push(
                    &mut pieces,
                    Piece {
                        len: stop.min(offset) - start,
                        ..*piece
                    },
                );
            }

            if !placed && stop >= offset {
                push(&mut pieces, added);
                placed = true;
            }

            // The part after the edit.
            if stop > end {
                let skip = end.saturating_sub(start);

                push(
                    &mut pieces,
                    Piece {
                        start: piece.start + skip,
                        len: piece.len - skip,
                        ..*piece
                    },
                );
            }
        }

        if !placed {
            push(&mut pieces, added);
        }

        self.pieces = pieces;
        self.starts.clear();

        let mut start = 0;

        for piece in &self.pieces {
            self.starts.push(start);
            start += piece.len;
        }

        self.len = start;
        removed
    }
}

/// Adds a piece at the end of a list, joining it to the last one when it goes straight on from
/// it, and leaving out an empty one.
///
/// # Arguments
///
/// * `pieces` - The list.
/// * `piece` - The piece.
fn push(pieces: &mut Vec<Piece>, piece: Piece) {
    if piece.len == 0 {
        return;
    }

    match pieces.last_mut() {
        Some(last) if last.from == piece.from && last.start + last.len == piece.start => {
            last.len += piece.len;
        }
        _ => pieces.push(piece),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the whole data.
    fn all(buffer: &Buffer) -> Vec<u8> {
        buffer.bytes(0, buffer.len())
    }

    #[test]
    fn edits_overwrite_insert_and_delete() {
        let mut buffer = Buffer::new(Box::new(b"abcdef".to_vec()));

        buffer.edit(1, 1, b"B", false);
        assert_eq!(all(&buffer), b"aBcdef");

        buffer.edit(3, 0, b"XY", false);
        assert_eq!(all(&buffer), b"aBcXYdef");

        buffer.edit(0, 2, b"", false);
        assert_eq!(all(&buffer), b"cXYdef");

        // At the end: appends.
        buffer.edit(6, 0, b"!", false);
        assert_eq!(all(&buffer), b"cXYdef!");
        assert_eq!(buffer.len(), 7);

        // Removing past the end removes what there is.
        buffer.edit(5, 10, b"", false);
        assert_eq!(all(&buffer), b"cXYde");
    }

    #[test]
    fn changed_bytes_are_marked() {
        let mut buffer = Buffer::new(Box::new(b"abcdef".to_vec()));

        buffer.edit(2, 0, b"XY", false);

        let mut bytes = [0; 8];
        let mut marks = [false; 8];

        assert_eq!(buffer.read(0, &mut bytes, Some(&mut marks)), 8);
        assert_eq!(&bytes, b"abXYcdef");
        assert_eq!(
            marks,
            [false, false, true, true, false, false, false, false]
        );
    }

    #[test]
    fn undo_and_redo_go_back_and_forth() {
        let mut buffer = Buffer::new(Box::new(b"abcdef".to_vec()));

        buffer.edit(0, 1, b"A", false);
        buffer.edit(3, 0, b"--", false);
        assert_eq!(all(&buffer), b"Abc--def");

        assert_eq!(buffer.undo().map(|edit| edit.offset), Some(3));
        assert_eq!(all(&buffer), b"Abcdef");
        assert!(buffer.undo().is_some());
        assert_eq!(all(&buffer), b"abcdef");
        assert!(buffer.undo().is_none());
        assert!(!buffer.can_undo());

        assert!(buffer.redo().is_some());
        assert!(buffer.redo().is_some());
        assert_eq!(all(&buffer), b"Abc--def");
        assert!(!buffer.can_redo());

        // A new edit forgets what was undone.
        buffer.undo();
        buffer.edit(0, 0, b">", false);
        assert!(!buffer.can_redo());
        assert_eq!(all(&buffer), b">Abcdef");
    }

    #[test]
    fn the_second_digit_of_a_byte_merges_with_the_first() {
        let mut buffer = Buffer::new(Box::new(vec![0x00, 0x11]));

        buffer.edit(0, 1, &[0x40], false);
        buffer.edit(0, 1, &[0x41], true);
        assert_eq!(all(&buffer), [0x41, 0x11]);

        buffer.undo();
        assert_eq!(all(&buffer), [0x00, 0x11]);
        assert!(!buffer.can_undo());
    }

    #[test]
    fn many_edits_keep_few_pieces_when_typed_in_a_row() {
        let mut buffer = Buffer::new(Box::new(vec![0; 1000]));

        for n in 0..100 {
            buffer.edit(500 + n, 0, &[n as u8], false);
        }

        assert_eq!(buffer.pieces.len(), 3);
        assert_eq!(buffer.len(), 1100);
        assert_eq!(buffer.bytes(598, 4), [98, 99, 0, 0]);
    }
}
