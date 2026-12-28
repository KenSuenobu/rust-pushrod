// Hex View: finding bytes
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

//! Finding bytes in a hex view's data, a chunk at a time so that the whole data is never held,
//! and reading the hex a user types.

use super::buffer::Buffer;

/// How many bytes a search reads at once.
const CHUNK: u64 = 1024 * 1024;

/// Reads bytes written in hex, such as a user types into a find field.
///
/// Two digits make a byte, in upper or lower case.  Spaces, commas, and a `0x` before a byte
/// may separate the bytes, and digits may also run on with nothing between them.
///
/// # Arguments
///
/// * `text` - The hex, such as `DE AD BE EF`, `deadbeef`, or `0xDE, 0xAD`.
///
/// # Returns
///
/// The bytes, or `None` if the text holds no byte, a character that is not a hex digit or a
/// separator, or a byte with only one digit.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::hex_view::parse_hex;
///
/// assert_eq!(parse_hex("DE AD be ef"), Some(vec![0xDE, 0xAD, 0xBE, 0xEF]));
/// assert_eq!(parse_hex("0x89, 0x50"), Some(vec![0x89, 0x50]));
/// assert_eq!(parse_hex("4E47"), Some(vec![0x4E, 0x47]));
/// assert_eq!(parse_hex("ABC"), None);
/// assert_eq!(parse_hex("zz"), None);
/// ```
pub fn parse_hex(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();

    for group in text.split(|c: char| c.is_whitespace() || c == ',') {
        let digits = group
            .strip_prefix("0x")
            .or_else(|| group.strip_prefix("0X"))
            .unwrap_or(group);

        if digits.len() % 2 != 0 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }

        for pair in digits.as_bytes().chunks(2) {
            let pair = std::str::from_utf8(pair).ok()?;

            bytes.push(u8::from_str_radix(pair, 16).ok()?);
        }
    }

    (!bytes.is_empty()).then_some(bytes)
}

/// Returns where a needle first starts in a slice.
///
/// # Arguments
///
/// * `hay` - The slice.
/// * `needle` - The bytes to find; not empty.
///
/// # Returns
///
/// The index, or `None`.
fn first_in(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len())
        .position(|window| window == needle)
}

/// Returns where a needle last starts in a slice.
///
/// # Arguments
///
/// * `hay` - The slice.
/// * `needle` - The bytes to find; not empty.
///
/// # Returns
///
/// The index, or `None`.
fn last_in(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len())
        .rposition(|window| window == needle)
}

/// Finds the first match at or after an offset.
///
/// # Arguments
///
/// * `buffer` - The data.
/// * `needle` - The bytes to find.
/// * `from` - The first offset a match may start at.
///
/// # Returns
///
/// Where the match starts, or `None` if there is none, or the needle is empty.
pub(crate) fn forward(buffer: &Buffer, needle: &[u8], from: u64) -> Option<u64> {
    let overlap = needle.len().checked_sub(1)? as u64;
    let mut at = from;

    while at + overlap < buffer.len() {
        let hay = buffer.bytes(at, CHUNK + overlap);

        if let Some(index) = first_in(&hay, needle) {
            return Some(at + index as u64);
        }

        at += CHUNK;
    }

    None
}

/// Finds the last match that starts before an offset.
///
/// # Arguments
///
/// * `buffer` - The data.
/// * `needle` - The bytes to find.
/// * `before` - Matches must start before this offset.
///
/// # Returns
///
/// Where the match starts, or `None` if there is none, or the needle is empty.
pub(crate) fn backward(buffer: &Buffer, needle: &[u8], before: u64) -> Option<u64> {
    let overlap = needle.len().checked_sub(1)? as u64;
    let mut end = (before.min(buffer.len()) + overlap).min(buffer.len());

    loop {
        let start = end.saturating_sub(CHUNK + overlap);
        let hay = buffer.bytes(start, end - start);

        if let Some(index) = last_in(&hay, needle) {
            return Some(start + index as u64);
        }

        if start == 0 {
            return None;
        }

        end = start + overlap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_read_in_its_usual_forms() {
        assert_eq!(parse_hex("49 48 44 52"), Some(b"IHDR".to_vec()));
        assert_eq!(parse_hex("  ff\t00 "), Some(vec![0xFF, 0x00]));
        assert_eq!(parse_hex("0XfF"), Some(vec![0xFF]));
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex(" , "), None);
        assert_eq!(parse_hex("4 9"), None);
        assert_eq!(parse_hex("é9"), None);
    }

    #[test]
    fn matches_are_found_both_ways() {
        let buffer = Buffer::new(Box::new(b"abcabcabc".to_vec()));

        assert_eq!(forward(&buffer, b"bc", 0), Some(1));
        assert_eq!(forward(&buffer, b"bc", 2), Some(4));
        assert_eq!(forward(&buffer, b"bc", 8), None);
        assert_eq!(forward(&buffer, b"", 0), None);
        assert_eq!(backward(&buffer, b"bc", 9), Some(7));
        assert_eq!(backward(&buffer, b"bc", 7), Some(4));
        assert_eq!(backward(&buffer, b"bc", 1), None);
        assert_eq!(backward(&buffer, b"abcabcabcd", 9), None);
    }

    #[test]
    fn a_match_across_two_chunks_is_found() {
        let mut bytes = vec![0; (CHUNK * 2) as usize];
        let at = CHUNK as usize - 2;

        bytes[at..at + 4].copy_from_slice(b"PNG!");

        let buffer = Buffer::new(Box::new(bytes));

        assert_eq!(forward(&buffer, b"PNG!", 0), Some(at as u64));
        assert_eq!(backward(&buffer, b"PNG!", CHUNK * 2), Some(at as u64));
        assert_eq!(backward(&buffer, b"PNG!", at as u64), None);
    }
}
