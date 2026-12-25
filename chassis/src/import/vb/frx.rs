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

//! # The records of a `.frx` file
//!
//! A Visual Basic form keeps what is not text on one line (pictures, long texts, and lists) in a
//! `.frx` file beside it, and refers to each by its offset.  The file has no index: how a record
//! is read depends on the property it belongs to.
//!
//! ```text
//! picture   u32 length + 8 | "lt\0\0" | u32 length | the picture's file
//! text      u8 length | text              Text = "Form1.frx":0000
//!           FF | u16 length | text
//!           u32 length | text             Caption = $"Form1.frx":0000
//! list      u16 count | u16 kind | (u16 length | text) for each
//! ```
//!
//! Numbers are little-endian.  Every read is checked against the file's end.

/// What comes before a picture's length.
const PICTURE: &[u8] = b"lt\0\0";

/// Reads a little-endian number.
///
/// # Arguments
///
/// * `bytes` - The file.
/// * `at` - Where it starts.
/// * `size` - Its bytes, at most 4.
///
/// # Returns
///
/// The number; `None` past the file's end.
fn number(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = bytes.get(at..at.checked_add(size)?)?;

    Some(
        bytes
            .iter()
            .rev()
            .fold(0, |n, byte| (n << 8) | usize::from(*byte)),
    )
}

/// Returns part of a file.
///
/// # Arguments
///
/// * `bytes` - The file.
/// * `at` - Where the part starts.
/// * `length` - Its length.
///
/// # Returns
///
/// The part; `None` past the file's end.
fn part(bytes: &[u8], at: usize, length: usize) -> Option<&[u8]> {
    bytes.get(at..at.checked_add(length)?)
}

/// Returns the picture at an offset.
///
/// # Arguments
///
/// * `bytes` - The file.
/// * `at` - The offset.
///
/// # Returns
///
/// The picture's own file, empty when the property holds no picture; `None` when there is no
/// picture record there.
pub(super) fn picture(bytes: &[u8], at: usize) -> Option<&[u8]> {
    // A control that is not one of Visual Basic's own puts a 16-byte class ID first.
    let start = [4, 20]
        .into_iter()
        .filter_map(|skip| at.checked_add(skip))
        .find(|&start| part(bytes, start, 4) == Some(PICTURE))?;

    part(bytes, start + 8, number(bytes, start + 4, 4)?)
}

/// Returns the text at an offset.
///
/// # Arguments
///
/// * `bytes` - The file.
/// * `at` - The offset.
/// * `long` - Whether the form marks it as long, with a `$`.
///
/// # Returns
///
/// The text's bytes; `None` when they are not there.
pub(super) fn text(bytes: &[u8], at: usize, long: bool) -> Option<&[u8]> {
    let (start, length) = if long {
        (at.checked_add(4)?, number(bytes, at, 4)?)
    } else if bytes.get(at) == Some(&0xFF) {
        (at.checked_add(3)?, number(bytes, at + 1, 2)?)
    } else {
        (at.checked_add(1)?, number(bytes, at, 1)?)
    };

    // Visual Basic counts one byte too many for some texts at the end of the file.
    part(bytes, start, length).or_else(|| part(bytes, start, length.checked_sub(1)?))
}

/// Returns the list at an offset.
///
/// # Arguments
///
/// * `bytes` - The file.
/// * `at` - The offset.
/// * `left` - The bytes of text that may still be read.  Each item takes its length and one more, for
///   the end of its line, even when the list turns out not to be whole.
///
/// # Returns
///
/// Each item's bytes; `None` when the list is not whole, or is longer than `left`.
pub(super) fn list<'a>(bytes: &'a [u8], at: usize, left: &mut usize) -> Option<Vec<&'a [u8]>> {
    let count = number(bytes, at, 2)?;
    let mut at = at.checked_add(4)?;
    let mut items = Vec::new();

    for _ in 0..count {
        let length = number(bytes, at, 2)?;

        *left = left.checked_sub(length + 1)?;
        items.push(part(bytes, at + 2, length)?);
        at += 2 + length;
    }

    Some(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_have_three_kinds_of_length() {
        let long = [&[0xFF, 0x2C, 0x01][..], &[b'x'; 300]].concat();

        assert_eq!(text(b"\x03abcd", 0, false), Some(&b"abc"[..]));
        assert_eq!(text(&long, 0, false).map(<[u8]>::len), Some(300));
        assert_eq!(text(b"..\x02\0\0\0hi", 2, true), Some(&b"hi"[..]));
        assert_eq!(text(b"\x04abc", 0, false), Some(&b"abc"[..]));
        assert_eq!(text(b"\x09abc", 0, false), None);
        assert_eq!(text(b"", usize::MAX, true), None);
    }

    #[test]
    fn lists_are_read_whole_or_not_at_all() {
        let bytes = b"\x02\0\x03\0\x03\0one\x03\0two";
        let read = |bytes, at, mut left| (list(bytes, at, &mut left), left);

        assert_eq!(read(bytes, 0, 8), (Some(vec![&b"one"[..], b"two"]), 0));
        // A list that is refused still takes what was read of it.
        assert_eq!(read(bytes, 0, 7), (None, 3));
        assert_eq!(read(&bytes[..bytes.len() - 1], 0, 10), (None, 2));
        assert_eq!(read(bytes, usize::MAX, 10), (None, 10));
    }

    #[test]
    fn pictures_are_found_by_their_mark() {
        let bytes = b"\x0B\0\0\0lt\0\0\x03\0\0\0GIF";

        assert_eq!(picture(bytes, 0), Some(&b"GIF"[..]));
        assert_eq!(picture(&bytes[..14], 0), None);
        assert_eq!(picture(b"\x08\0\0\0lt\0\0\0\0\0\0", 0), Some(&b""[..]));
        assert_eq!(picture(b"\x03abc", 0), None);
        assert_eq!(picture(bytes, usize::MAX), None);
    }
}
