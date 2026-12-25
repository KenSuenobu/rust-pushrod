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

//! # The names of a resource file's objects
//!
//! A `.rsc` file has no names.  Its editor saved them in a file beside it:
//!
//! * **`.hrd`** (Interface): an 8-byte header, then entries of a type, a filler byte, a tree and
//!   an object number, and a name ending in a zero byte.  Numbers are big-endian.
//! * **`.rsd`**: records of 16 bytes: a count, flags, a tree and an object number, what the name
//!   is of, the tree's kind, and 8 bytes of name.  Numbers are big-endian.
//! * **`.h`**: `#define NAME 3 /* BUTTON in tree MAIN */` lines.  The comment says what the
//!   number counts, so a line without one names nothing.

use std::collections::HashMap;

use crate::import::captions::decode;

/// The most names kept from one file.
const MAX_NAMES: usize = 20_000;

/// The names, by what they are of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Names {
    /// Trees, by number.
    pub trees: HashMap<usize, String>,
    /// Objects, by tree and number within it.
    pub objects: HashMap<(usize, usize), String>,
    /// Free strings and alerts, by number.
    pub strings: HashMap<usize, String>,
    /// Free images, by number.
    pub images: HashMap<usize, String>,
    /// How many names could not be placed.
    pub unplaced: usize,
}

impl Names {
    /// Returns whether no name was read.
    ///
    /// # Returns
    ///
    /// Whether there is none.
    fn is_empty(&self) -> bool {
        self.trees.is_empty()
            && self.objects.is_empty()
            && self.strings.is_empty()
            && self.images.is_empty()
    }
}

/// Returns a name from its bytes, up to a zero byte.
///
/// # Arguments
///
/// * `bytes` - The bytes.
///
/// # Returns
///
/// The name.
fn name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());

    decode(&bytes[..end]).trim().to_string()
}

/// Reads an `.hrd` file.
///
/// # Arguments
///
/// * `bytes` - The file.
///
/// # Returns
///
/// The names; `None` when it is not one of version 1.
pub(super) fn hrd(bytes: &[u8]) -> Option<Names> {
    let mut rest = bytes.strip_prefix(&[0, 1])?.get(6..)?;
    let mut names = Names::default();

    for _ in 0..MAX_NAMES {
        let [kind, _, t0, t1, o0, o1, after @ ..] = rest else {
            break;
        };
        let tree = usize::from(u16::from_be_bytes([*t0, *t1]));
        let object = usize::from(u16::from_be_bytes([*o0, *o1]));
        let end = after.iter().position(|b| *b == 0).unwrap_or(after.len());
        let name = name(&after[..end]);

        match kind {
            0 | 1 => names.trees.insert(tree, name),
            2 | 3 => names.strings.insert(tree, name),
            4 => names.images.insert(tree, name),
            5 => names.objects.insert((tree, object), name),
            // The end of the file.
            6 => break,
            // A prefix for the generated source.
            _ => None,
        };

        rest = after.get(end + 1..).unwrap_or_default();
    }

    Some(names)
}

/// Reads an `.rsd` file.
///
/// # Arguments
///
/// * `bytes` - The file.
///
/// # Returns
///
/// The names; `None` when it holds none.
pub(super) fn rsd(bytes: &[u8]) -> Option<Names> {
    let count = usize::from(u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]));
    let mut names = Names::default();

    for record in bytes.as_chunks::<16>().0.iter().take(count.min(MAX_NAMES)) {
        let (tree, object) = (usize::from(record[4]), usize::from(record[5]));
        let (of, kind) = (record[6], record[7]);
        let name = name(&record[8..]);

        match (of, kind) {
            (1, 0) => names.objects.insert((tree, object), name),
            // Unknown, free, menu, and dialog trees.
            (0, 0..=3) => names.trees.insert(object, name),
            // Alerts and free strings.
            (0, 4 | 5) => names.strings.insert(object, name),
            (0, 6) | (1, 2) => names.images.insert(object, name),
            _ => None,
        };
    }

    Some(names).filter(|n| !n.is_empty())
}

/// What a line of an `.h` file numbers.
enum Of<'a> {
    /// A tree.
    Tree,
    /// An object of the tree with this name or `#number`.
    Object(&'a str),
    /// A free string or alert.
    String,
    /// A free image.
    Image,
}

/// Returns what a comment says its line numbers.
///
/// # Arguments
///
/// * `comment` - The comment.
///
/// # Returns
///
/// What it is; `None` for a comment that does not say.
fn of(comment: &str) -> Option<Of<'_>> {
    let lower = comment.to_ascii_lowercase();

    if let Some(at) = lower.find("in tree") {
        let tree = comment[at + "in tree".len()..].split_whitespace().next()?;

        return Some(Of::Object(tree));
    }

    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));

    if has(&["alert", "string", "meldung"]) {
        Some(Of::String)
    } else if has(&["image", "bild"]) {
        Some(Of::Image)
    } else if has(&["tree", "form", "dial", "menu", "menü", "baum"]) {
        Some(Of::Tree)
    } else {
        None
    }
}

/// Reads an `.h` file.
///
/// # Arguments
///
/// * `bytes` - The file.
///
/// # Returns
///
/// The names, with the number of `#define` lines that do not say what they number.
pub(super) fn header(bytes: &[u8]) -> Names {
    let text = decode(bytes);
    let mut names = Names::default();
    let mut objects = Vec::new();

    for line in text.lines().take(MAX_NAMES) {
        let Some(rest) = line.trim_start().strip_prefix("#define") else {
            continue;
        };
        let (code, comment) = rest
            .split_once("/*")
            .or_else(|| rest.split_once("//"))
            .unwrap_or((rest, ""));
        let mut words = code.split_whitespace();
        let (Some(name), Some(number)) = (words.next(), words.next()) else {
            continue;
        };
        let Ok(number) = number.parse::<usize>() else {
            continue;
        };
        let comment = comment.split("*/").next().unwrap_or_default();

        match of(comment) {
            Some(Of::Tree) => {
                names.trees.insert(number, name.to_string());
            }
            Some(Of::String) => {
                names.strings.insert(number, name.to_string());
            }
            Some(Of::Image) => {
                names.images.insert(number, name.to_string());
            }
            Some(Of::Object(tree)) => objects.push((tree.to_string(), number, name.to_string())),
            None => names.unplaced += 1,
        }
    }

    // A tree may be named after its objects.
    let trees: HashMap<String, usize> = names
        .trees
        .iter()
        .map(|(number, name)| (name.to_ascii_lowercase(), *number))
        .collect();

    for (tree, number, name) in objects {
        let found = match tree.strip_prefix('#') {
            Some(number) => number.parse().ok(),
            None => trees.get(&tree.to_ascii_lowercase()).copied(),
        };

        match found {
            Some(tree) => {
                names.objects.insert((tree, number), name);
            }
            None => names.unplaced += 1,
        }
    }

    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_comments_say_what_is_numbered() {
        let names = header(
            b"#define OK 3 /* BUTTON in tree MAIN */\n\
              #define MAIN 0 /* form/dialog */\n\
              #define NAME 2 /* OBJECT in TREE #1 */\n\
              #define MENU 1 /* TREE */\n\
              #define HELLO 0 /* Free string */\n\
              #define SURE 1 /* Alert string */\n\
              #define LOGO 0 /* Free image */\n\
              #define LOST 4 /* BUTTON in tree NOWHERE */\n\
              #define BARE 5\n",
        );

        assert_eq!(names.trees[&0], "MAIN");
        assert_eq!(names.trees[&1], "MENU");
        assert_eq!(names.objects[&(0, 3)], "OK");
        assert_eq!(names.objects[&(1, 2)], "NAME");
        assert_eq!(names.strings[&0], "HELLO");
        assert_eq!(names.strings[&1], "SURE");
        assert_eq!(names.images[&0], "LOGO");
        assert_eq!(names.unplaced, 2);
    }

    #[test]
    fn hrd_entries_are_read_up_to_the_end_entry() {
        let mut file = vec![0, 1, 0, 1, 0, 0, 0, 0];

        for (kind, tree, object, name) in [
            (0u8, 0u8, 0u8, "MAIN"),
            (5, 0, 3, "OK"),
            (3, 1, 0, "HELLO"),
            (6, 0, 0, ""),
            (5, 0, 4, "AFTER"),
        ] {
            file.extend([kind, 0, 0, tree, 0, object]);
            file.extend(name.as_bytes());
            file.push(0);
        }

        let names = hrd(&file).unwrap();

        assert_eq!(names.trees[&0], "MAIN");
        assert_eq!(names.objects[&(0, 3)], "OK");
        assert_eq!(names.strings[&1], "HELLO");
        assert_eq!(names.objects.len(), 1);
        assert!(hrd(b"\0\x02rest of it").is_none());
    }

    #[test]
    fn rsd_records_are_16_bytes() {
        let record = |tree, object, of, kind, name: &[u8; 8]| {
            let mut record = vec![0, 4, 0, 0, tree, object, of, kind];

            record.extend(name);
            record
        };
        let file = [
            record(0, 1, 0, 3, b"MAIN\0\0\0\0"),
            record(1, 3, 1, 0, b"OKBUTTON"),
            record(0, 2, 0, 5, b"HELLO\0\0\0"),
            record(0, 0, 0, 6, b"LOGO\0\0\0\0"),
        ]
        .concat();
        let names = rsd(&file).unwrap();

        assert_eq!(names.trees[&1], "MAIN");
        assert_eq!(names.objects[&(1, 3)], "OKBUTTON");
        assert_eq!(names.strings[&2], "HELLO");
        assert_eq!(names.images[&0], "LOGO");
        assert!(rsd(b"\0").is_none());
    }
}
