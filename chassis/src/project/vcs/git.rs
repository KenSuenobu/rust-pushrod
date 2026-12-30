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

//! Reads a project's Git repository, for [`vcs::read`](super::read).  It is left out of the browser
//! build, which has no repository to read.

use std::collections::HashMap;
use std::path::Path;

use git2::{Repository, Status};
use pushrod::form::FormFile;

use super::{Change, VcsStatus};
use crate::project::resources::{self, ResourceKind};
use crate::project::{HANDLERS_DIR, form_module};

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
/// cannot be read), in which case nothing is marked.
pub(super) fn read(
    root: &Path,
    resource_path: Option<&Path>,
    current: Option<&FormFile>,
) -> Option<VcsStatus> {
    let repo = Repository::discover(root).ok()?;
    // storage-check: allow (Git's working folder is on disk; paths are only compared with it)
    let workdir = repo.workdir()?.canonicalize().ok()?;
    let relative = |path: &Path| -> Option<String> {
        // storage-check: allow (resolves the path to compare it with Git's working folder)
        let path = path.canonicalize().ok()?;

        Some(
            path.strip_prefix(&workdir)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/"),
        )
    };
    let mut status = VcsStatus {
        branch: branch(&repo),
        marks: HashMap::new(),
    };
    let (Some(current), Some(resource_rel)) = (current, resource_path.and_then(relative)) else {
        return Some(status);
    };
    let committed = committed_file(&repo, &resource_rel);
    let new_file = committed.is_none() && file_status(&repo, &resource_rel).is_some();

    for kind in ResourceKind::ALL {
        for name in resources::names(current, kind) {
            let change = if new_file {
                Some(Change::Added)
            } else {
                committed
                    .as_ref()
                    .and_then(|old| compare(old, current, kind, &name))
            };
            let change = if kind == ResourceKind::Forms {
                let handler = root
                    .join(HANDLERS_DIR)
                    .join(format!("{}.rs", form_module(&name)));

                change.or_else(|| handler_change(&repo, &relative(&handler)?))
            } else {
                change
            };

            if let Some(change) = change {
                status.marks.insert((kind, name), change);
            }
        }
    }

    Some(status)
}

/// Returns the current branch.
///
/// # Arguments
///
/// * `repo` - The repository.
///
/// # Returns
///
/// The branch's name; the short commit ID for a detached head; `HEAD` when neither is known.
fn branch(repo: &Repository) -> String {
    match repo.head() {
        Ok(head) if head.is_branch() => head.shorthand().unwrap_or("HEAD").to_string(),
        Ok(head) => head
            .target()
            .map(|id| id.to_string().chars().take(7).collect())
            .unwrap_or_else(|| "HEAD".to_string()),
        // A new repository has no commit yet: its branch is what HEAD points at.
        Err(_) => repo
            .find_reference("HEAD")
            .ok()
            .and_then(|head| head.symbolic_target().ok().flatten().map(str::to_string))
            .map(|target| target.trim_start_matches("refs/heads/").to_string())
            .unwrap_or_else(|| "HEAD".to_string()),
    }
}

/// Reads the committed version of the resource file.
///
/// # Arguments
///
/// * `repo` - The repository.
/// * `rel` - The resource file's path in the repository.
///
/// # Returns
///
/// The file at the last commit; `None` when it is not committed or cannot be read.
fn committed_file(repo: &Repository, rel: &str) -> Option<FormFile> {
    let tree = repo.head().ok()?.peel_to_tree().ok()?;
    let entry = tree.get_path(Path::new(rel)).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;

    FormFile::from_bytes(blob.content()).ok()
}

/// Returns Git's status of one file, when it has a change.
///
/// # Arguments
///
/// * `repo` - The repository.
/// * `rel` - The file's path in the repository.
///
/// # Returns
///
/// The status; `None` for an unchanged, ignored, or unknown file.
fn file_status(repo: &Repository, rel: &str) -> Option<Status> {
    let status = repo.status_file(Path::new(rel)).ok()?;

    (!status.is_empty() && !status.contains(Status::IGNORED)).then_some(status)
}

/// Returns how a form's handler file differs from the last commit.
///
/// # Arguments
///
/// * `repo` - The repository.
/// * `rel` - The handler file's path in the repository.
///
/// # Returns
///
/// `Added` for a new file, `Modified` for a changed one, `None` otherwise.
fn handler_change(repo: &Repository, rel: &str) -> Option<Change> {
    let status = file_status(repo, rel)?;

    Some(if status.intersects(Status::WT_NEW | Status::INDEX_NEW) {
        Change::Added
    } else {
        Change::Modified
    })
}

/// Compares one resource with the committed resource file.
///
/// # Arguments
///
/// * `old` - The committed resource file.
/// * `new` - The open one.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name in `new`.
///
/// # Returns
///
/// `Added` when `old` has no such resource, `Modified` when it differs, `None` when it is equal.
fn compare(old: &FormFile, new: &FormFile, kind: ResourceKind, name: &str) -> Option<Change> {
    let res = (&old.resources, &new.resources);

    let same = match kind {
        ResourceKind::Forms => {
            let new_form = new.form(name)?;

            old.form_by_id(new_form.id).map(|old_form| {
                old_form.name == new_form.name
                    && fingerprint(old, old_form.root) == fingerprint(new, new_form.root)
            })
        }
        ResourceKind::Menus => res
            .0
            .menus
            .by_name(name)
            .map(|e| Some(e) == res.1.menus.by_name(name)),
        ResourceKind::Strings => res
            .0
            .strings
            .by_name(name)
            .map(|e| Some(e) == res.1.strings.by_name(name)),
        ResourceKind::Images => res
            .0
            .images
            .by_name(name)
            .map(|e| Some(e) == res.1.images.by_name(name)),
        ResourceKind::Icons => res
            .0
            .icons
            .by_name(name)
            .map(|e| Some(e) == res.1.icons.by_name(name)),
        ResourceKind::Files => res
            .0
            .files
            .by_name(name)
            .map(|e| Some(e) == res.1.files.by_name(name)),
    };

    match same {
        None => Some(Change::Added),
        Some(false) => Some(Change::Modified),
        Some(true) => None,
    }
}

/// Describes a form's widgets as text, so two versions compare equal when they hold the same
/// widgets with the same settings, whatever their object numbers.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
///
/// # Returns
///
/// A text that is the same for the same widget tree.
fn fingerprint(file: &FormFile, root: u32) -> String {
    let mut out = String::new();

    describe(file, root, &mut out, 0);
    out
}

/// Appends one object and, below it, its children to a fingerprint.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object's number.
/// * `out` - The fingerprint being built.
/// * `depth` - How deep the object is; stops a damaged, looping tree.
fn describe(file: &FormFile, number: u32, out: &mut String, depth: usize) {
    use std::fmt::Write;

    let Some(object) = file.objects.get(number as usize) else {
        return;
    };

    let _ = write!(
        out,
        "({} {} {} {} {} {} {} {} {:?}",
        object.type_name,
        object.x,
        object.y,
        object.width,
        object.height,
        object.behavior,
        object.state,
        object.anchors,
        object.properties
    );

    if depth < file.objects.len() {
        for child in file.children(number) {
            describe(file, child, out, depth + 1);
        }
    }

    out.push(')');
}

/// Returns whether Git ignores a path of the project; see [`vcs::is_ignored`](super::is_ignored).
///
/// # Arguments
///
/// * `root` - The project's folder.
/// * `rel` - The path, relative to the project.
///
/// # Returns
///
/// `true` when the project's repository ignores the path; `false` outside a repository.
pub(super) fn is_ignored(root: &Path, rel: &Path) -> bool {
    let Ok(repo) = Repository::discover(root) else {
        return false;
    };
    // storage-check: allow (Git's working folder is on disk; paths are only compared with it)
    let Some(workdir) = repo.workdir().and_then(|dir| dir.canonicalize().ok()) else {
        return false;
    };
    // storage-check: allow (resolves the project's folder to compare it with Git's)
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    let Ok(inside) = root.strip_prefix(&workdir) else {
        return false;
    };

    repo.is_path_ignored(inside.join(rel)).unwrap_or(false)
}
