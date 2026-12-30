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

//! # Source control status
//!
//! When a project lives in a Git repository, the project drawer marks the resources and forms
//! that changed since the last commit (`M`) or that are new (`A`), and the status bar shows the
//! branch.  Everything here is **read-only**: Chassis never stages, commits, or checks out.
//! Committing stays in the developer's own tools.
//!
//! A project outside a Git repository reads as `None` from [`read`], and nothing is marked.  So
//! does every project in a browser, where there is no repository.
//!
//! | Resource | Marked `A` when | Marked `M` when |
//! |---|---|---|
//! | A resource of any kind | the resource file is new, or the resource is not in the committed one | the resource differs from the committed one |
//! | A form | as above, or its handler file `src/forms/<form>.rs` is new | its widgets differ from the committed ones, or its handler file changed |
//!
//! ```mermaid
//! flowchart LR
//!     root[Project folder] --> discover{In a Git repository?}
//!     discover -->|no| none[None: nothing is marked]
//!     discover -->|yes| head[Committed resource file]
//!     head --> compare[Compare entry by entry with the open one]
//!     handlers[Handler files' status] --> compare
//!     compare --> marks[VcsStatus: branch and marks]
//! ```

use std::collections::HashMap;
use std::path::Path;

use pushrod::form::FormFile;

use super::resources::ResourceKind;

#[cfg(not(target_os = "emscripten"))]
mod git;

/// How a resource differs from the last commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The resource changed since the last commit; marked `M`.
    Modified,
    /// The resource is new; marked `A`.
    Added,
}

impl Change {
    /// Returns the letter that marks the change in the project drawer.
    ///
    /// # Returns
    ///
    /// `M` for a modified resource, `A` for a new one.
    pub fn letter(self) -> char {
        match self {
            Change::Modified => 'M',
            Change::Added => 'A',
        }
    }
}

/// What source control says about a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VcsStatus {
    /// The current branch, such as `main`; a detached head shows its short commit ID.
    pub branch: String,
    /// The changed and new resources, by kind and name.  Unchanged ones are not listed.
    pub marks: HashMap<(ResourceKind, String), Change>,
}

impl VcsStatus {
    /// Returns how a resource differs from the last commit.
    ///
    /// # Arguments
    ///
    /// * `kind` - The resource's kind.
    /// * `name` - The resource's name.
    ///
    /// # Returns
    ///
    /// The change, or `None` for an unchanged resource.
    pub fn change(&self, kind: ResourceKind, name: &str) -> Option<Change> {
        self.marks.get(&(kind, name.to_string())).copied()
    }
}

/// Returns the text a drawer entry shows: the name, then two spaces and the letter of its change.
///
/// # Arguments
///
/// * `name` - The resource's name.
/// * `change` - How it differs from the last commit, if it does.
///
/// # Returns
///
/// `ContactDialog  M`, or just the name for an unchanged resource.
pub fn label(name: &str, change: Option<Change>) -> String {
    match change {
        Some(change) => format!("{name}  {}", change.letter()),
        None => name.to_string(),
    }
}

/// Returns the name in a drawer entry's text, without its mark.  Names are identifiers, so
/// they never hold two spaces.
///
/// # Arguments
///
/// * `item` - The entry's text, as [`label`] made it.
///
/// # Returns
///
/// The resource's name.
pub fn plain(item: &str) -> &str {
    item.split("  ").next().unwrap_or(item)
}

/// Reads the project's status from Git.
///
/// # Arguments
///
/// * `root` - The project's folder.
/// * `resource_path` - The resource file's path; `None` when the project has none.
/// * `current` - The resource file as it is open, with unsaved edits; `None` when none is open.
///
/// # Returns
///
/// The branch and the marks, or `None` when the project is not in a Git repository (or Git
/// cannot be read) or Chassis runs in a browser, in which case nothing is marked.
pub fn read(
    root: &Path,
    resource_path: Option<&Path>,
    current: Option<&FormFile>,
) -> Option<VcsStatus> {
    #[cfg(not(target_os = "emscripten"))]
    {
        git::read(root, resource_path, current)
    }

    #[cfg(target_os = "emscripten")]
    {
        let _ = (root, resource_path, current);
        None
    }
}

/// Returns whether Git ignores a path of the project, so it would not be committed.  The
/// [debug configurations](crate::debug) use it to see whether RustRover's shared run
/// configurations would reach the rest of the team.
///
/// # Arguments
///
/// * `root` - The project's folder.
/// * `rel` - The path, relative to the project, such as `.idea/runConfigurations/x.xml`.
///
/// # Returns
///
/// `true` when the project is in a Git repository that ignores the path; `false` otherwise, and
/// always in a browser.
pub fn is_ignored(root: &Path, rel: &Path) -> bool {
    #[cfg(not(target_os = "emscripten"))]
    {
        git::is_ignored(root, rel)
    }

    #[cfg(target_os = "emscripten")]
    {
        let _ = (root, rel);
        false
    }
}
