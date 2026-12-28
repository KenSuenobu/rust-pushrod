// Diff View: folder comparison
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

//! The folder comparison behind the diff view: two listings merged into one tree, each entry
//! marked new, missing, changed, or the same.

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::Path;

use super::{Change, FolderEntry, FolderItem};

/// What one side holds at a path: whether it is a folder, and its fingerprint.
type Held = (bool, u64);

/// Merges two folder listings into one tree.  A path in both is the same when both are folders,
/// or both are files with the same fingerprint, and changed otherwise; a folder in both is
/// changed when anything inside it differs.  A path only in `old` is removed (missing from the
/// new folder), one only in `new` is added.  A listed path's folders are added when the listing
/// leaves them out.
///
/// # Arguments
///
/// * `old` - The old (left) folder's items.
/// * `new` - The new (right) folder's items.
///
/// # Returns
///
/// The entries in tree order: each folder before what it holds, names in byte order.
pub(super) fn compare(old: &[FolderItem], new: &[FolderItem]) -> Vec<FolderEntry> {
    let mut merged: BTreeMap<Vec<String>, (Option<Held>, Option<Held>)> = BTreeMap::new();

    for (items, left) in [(old, true), (new, false)] {
        for item in items {
            let parts = split(&item.path);

            for depth in 1..parts.len() {
                let slot = merged.entry(parts[..depth].to_vec()).or_default();

                place(slot, left, (true, 0));
            }

            if !parts.is_empty() {
                place(
                    merged.entry(parts).or_default(),
                    left,
                    (item.folder, item.fingerprint),
                );
            }
        }
    }

    let mut entries: Vec<(Vec<String>, FolderEntry)> = merged
        .into_iter()
        .map(|(parts, sides)| {
            let (folder, change) = match sides {
                (Some(a), Some(b)) if a.0 && b.0 => (true, Change::Same),
                (Some(a), Some(b)) if a == b => (false, Change::Same),
                (Some(_), Some(_)) => (false, Change::Changed),
                (Some(a), None) => (a.0, Change::Removed),
                (None, Some(b)) => (b.0, Change::Added),
                (None, None) => (false, Change::Same),
            };
            let entry = FolderEntry {
                path: parts.join("/"),
                folder,
                change,
            };

            (parts, entry)
        })
        .collect();

    // A folder in both is changed when anything inside it differs.  Children come after their
    // folder, so walking backwards sees every child before its folder.
    let mut differs: Vec<Vec<String>> = Vec::new();

    for (parts, entry) in entries.iter_mut().rev() {
        let inside = differs
            .iter()
            .any(|d| d.len() > parts.len() && d.starts_with(parts));

        if inside {
            differs.retain(|d| !(d.len() > parts.len() && d.starts_with(parts)));

            if entry.change == Change::Same {
                entry.change = Change::Changed;
            }
        }

        if entry.change != Change::Same {
            differs.push(parts.clone());
        }
    }

    entries.into_iter().map(|(_, entry)| entry).collect()
}

/// Records what one side holds at a path, keeping a folder already recorded there when the
/// side's listing only implies it.
///
/// # Arguments
///
/// * `slot` - The old and new sides at the path.
/// * `left` - `true` for the old side.
/// * `held` - What the side holds.
fn place(slot: &mut (Option<Held>, Option<Held>), left: bool, held: Held) {
    let side = if left { &mut slot.0 } else { &mut slot.1 };

    if side.is_none() || !held.0 {
        *side = Some(held);
    }
}

/// Splits a relative path into its names, at `/` or `\`, leaving out empty names and `.`.
///
/// # Arguments
///
/// * `path` - The path.
///
/// # Returns
///
/// The names, outermost first.
fn split(path: &str) -> Vec<String> {
    path.split(['/', '\\'])
        .filter(|name| !name.is_empty() && *name != ".")
        .map(str::to_string)
        .collect()
}

/// Lists a folder on disk, everything inside it at every depth.  A file's fingerprint is a hash
/// of its length and bytes; a link is not followed, and its fingerprint is a hash of where it
/// points.
///
/// # Arguments
///
/// * `root` - The folder.
///
/// # Returns
///
/// The items, with paths relative to `root`.
///
/// # Errors
///
/// Returns the first error reading a folder or a file.
pub(super) fn scan(root: &Path) -> io::Result<Vec<FolderItem>> {
    let mut items = Vec::new();
    let mut pending = vec![String::new()];

    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(root.join(&relative))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if relative.is_empty() {
                name
            } else {
                format!("{relative}/{name}")
            };
            let kind = entry.file_type()?;
            let mut hasher = DefaultHasher::new();

            if kind.is_dir() {
                pending.push(path.clone());
                items.push(FolderItem::folder(path));
                continue;
            }

            if kind.is_symlink() {
                fs::read_link(entry.path())?.hash(&mut hasher);
            } else {
                let bytes = fs::read(entry.path())?;

                bytes.len().hash(&mut hasher);
                bytes.hash(&mut hasher);
            }

            items.push(FolderItem::file(path, hasher.finish()));
        }
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns each entry as its path and change.
    fn marks(entries: &[FolderEntry]) -> Vec<(&str, Change)> {
        entries
            .iter()
            .map(|e| (e.path.as_str(), e.change))
            .collect()
    }

    #[test]
    fn paths_split_at_either_slash() {
        assert_eq!(split("a/b\\c"), ["a", "b", "c"]);
        assert_eq!(split("./a//b/"), ["a", "b"]);
        assert!(split("").is_empty());
    }

    #[test]
    fn missing_folders_of_a_listing_are_implied() {
        let old = [FolderItem::file("src/lib.rs", 1)];
        let new = [FolderItem::file("src/lib.rs", 1)];

        assert_eq!(
            marks(&compare(&old, &new)),
            [("src", Change::Same), ("src/lib.rs", Change::Same)]
        );
        assert!(compare(&old, &new)[0].folder);
    }

    #[test]
    fn a_file_turned_folder_is_changed() {
        let old = [FolderItem::file("docs", 1)];
        let new = [FolderItem::folder("docs")];

        assert_eq!(marks(&compare(&old, &new)), [("docs", Change::Changed)]);
    }
}
