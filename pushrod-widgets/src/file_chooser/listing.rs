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

//! What a file chooser lists: reading a folder, sorting its entries, and matching file names
//! against a filter.  Nothing here touches a widget, so it can be tested on its own.

use std::path::Path;

/// The name of the entry that goes up to the parent folder.
pub const PARENT: &str = "..";

/// One row of the file list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The file or folder name, without any path; [`PARENT`] for the parent folder.
    pub name: String,
    /// Whether the entry is a folder.
    pub is_dir: bool,
}

impl Entry {
    /// Returns the text the list shows: the name, with a `/` after a folder's.
    ///
    /// # Returns
    ///
    /// `src/` for a folder named `src`; the name alone for a file or the parent entry.
    pub fn label(&self) -> String {
        if self.is_dir && self.name != PARENT {
            format!("{}/", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// Returns whether a name matches one pattern, where `*` stands for any run of characters
/// (including none) and `?` for exactly one.  Letters match in either case.
///
/// # Arguments
///
/// * `name` - The file name.
/// * `pattern` - The pattern, such as `*.rs`.
///
/// # Returns
///
/// `true` if the whole name matches the whole pattern.
pub fn matches_pattern(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    let pattern: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let (mut n, mut p) = (0, 0);
    // Where to resume after the last `*` when a later character fails to match.
    let mut star: Option<(usize, usize)> = None;

    while n < name.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            n += 1;
            p += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if let Some((star_p, star_n)) = star {
            p = star_p + 1;
            n = star_n + 1;
            star = Some((star_p, star_n + 1));
        } else {
            return false;
        }
    }

    pattern[p..].iter().all(|c| *c == '*')
}

/// Splits a filter into its patterns.
///
/// # Arguments
///
/// * `filter` - The filter text; see [`matches_filter`].
///
/// # Returns
///
/// The patterns without the space around them, leaving out empty ones.
pub(super) fn patterns(filter: &str) -> impl Iterator<Item = &str> {
    filter
        .split([',', ';'])
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
}

/// Returns whether a name passes a filter: a list of patterns separated by commas or
/// semicolons, such as `*.png, *.bmp`.  An empty filter passes every name.
///
/// # Arguments
///
/// * `name` - The file name.
/// * `filter` - The filter text.
///
/// # Returns
///
/// `true` if the filter is empty or the name matches any of its patterns.
pub fn matches_filter(name: &str, filter: &str) -> bool {
    let mut patterns = patterns(filter).peekable();

    patterns.peek().is_none() || patterns.any(|pattern| matches_pattern(name, pattern))
}

/// Lists a folder: the parent entry (unless the folder has no parent), then the folders, then
/// the files that pass the filter; folders and files are each sorted by name, ignoring case.
/// Nothing is hidden.  The filter applies to files only, so a folder can always be entered.
///
/// # Arguments
///
/// * `dir` - The folder to list.
/// * `filter` - The filter for file names; see [`matches_filter`].
///
/// # Returns
///
/// The entries in the order shown.  A folder that cannot be read lists only its parent entry.
pub fn list_folder(dir: &Path, filter: &str) -> Vec<Entry> {
    let mut folders = Vec::new();
    let mut files = Vec::new();

    if let Ok(reader) = std::fs::read_dir(dir) {
        for item in reader.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            // `Path::is_dir` follows links, so a link to a folder can be entered.
            let is_dir = item.path().is_dir();

            if is_dir {
                folders.push(Entry { name, is_dir });
            } else if matches_filter(&name, filter) {
                files.push(Entry { name, is_dir });
            }
        }
    }

    let by_name = |a: &Entry, b: &Entry| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    };

    folders.sort_by(by_name);
    files.sort_by(by_name);

    let mut entries = Vec::with_capacity(folders.len() + files.len() + 1);

    if dir.parent().is_some() {
        entries.push(Entry {
            name: PARENT.to_string(),
            is_dir: true,
        });
    }

    entries.extend(folders);
    entries.extend(files);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_stars_and_question_marks() {
        assert!(matches_pattern("main.rs", "*.rs"));
        assert!(matches_pattern("main.rs", "*"));
        assert!(matches_pattern("main.rs", "m??n.*"));
        assert!(matches_pattern("main.rs", "main.rs"));
        assert!(matches_pattern("a.tar.gz", "*.tar.*"));
        assert!(matches_pattern("", "*"));
        assert!(!matches_pattern("main.rs", "*.md"));
        assert!(!matches_pattern("main.rs", "main"));
        assert!(!matches_pattern("main.rs", "?.rs"));
        assert!(!matches_pattern("", "?"));
    }

    #[test]
    fn patterns_ignore_case() {
        assert!(matches_pattern("PHOTO.PNG", "*.png"));
        assert!(matches_pattern("photo.png", "*.PNG"));
    }

    #[test]
    fn a_filter_is_a_list_of_patterns_and_empty_passes_everything() {
        assert!(matches_filter("a.png", "*.bmp, *.png"));
        assert!(matches_filter("a.bmp", "*.bmp;*.png"));
        assert!(!matches_filter("a.txt", "*.bmp, *.png"));
        assert!(matches_filter("a.txt", ""));
        assert!(matches_filter("a.txt", " , "));
    }

    #[test]
    fn a_folder_label_ends_with_a_slash_but_the_parent_does_not() {
        let entry = |name: &str, is_dir| Entry {
            name: name.to_string(),
            is_dir,
        };

        assert_eq!(entry("src", true).label(), "src/");
        assert_eq!(entry("main.rs", false).label(), "main.rs");
        assert_eq!(entry(PARENT, true).label(), "..");
    }
}
