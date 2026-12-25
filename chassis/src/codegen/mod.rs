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

//! # Code generation rules
//!
//! What Chassis writes, when, and what it never touches, so developers can trust that Chassis
//! never destroys their code:
//!
//! 1. Chassis rewrites only `src/generated/`, and lays out what it writes as `rustfmt` does
//!    ([`write_generated`]).
//! 2. It creates `src/main.rs` once ([`create_main`]) and `src/forms/<form>.rs` once
//!    ([`Project::create_stub`]); a file that exists is never overwritten.
//! 3. Afterwards it only appends handler stubs ([`insert_handler_stub`]) and renames a handler's
//!    name in its signature ([`rename_handler`]).  The designer deletes a handler only when the
//!    developer says so, and Undo brings it back ([`sync`](crate::code::sync)).
//! 4. Handlers are connected to the engine by generated wiring ([`wiring`]), never by code the
//!    developer writes.
//! 5. It never edits a function body.  Both edits change the file by splicing text at one place;
//!    every other byte is kept as it was, and the result is parsed again before it is written.

mod format;
pub mod wiring;

use std::path::{Path, PathBuf};

use crate::project::{GENERATED_DIR, HANDLERS_DIR, Project, ProjectError, handlers};

/// Words that cannot name a function (strict and reserved keywords).
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "gen", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// The project-relative path of the application's entry point.
pub const MAIN_FILE: &str = "src/main.rs";

/// Formats source written by one of Chassis's generators, as `rustfmt` would, after checking that
/// it is valid Rust.  It starts no program, so the result is the same on every platform, and in
/// the [browser](crate::web).  It isn't for code a developer wrote: it lays
/// out only what the generators write.
///
/// # Arguments
///
/// * `source` - The Rust source text.
///
/// # Returns
///
/// The formatted source, with `\n` line endings.
///
/// # Errors
///
/// [`ProjectError::Handlers`] if the source isn't valid Rust.
pub fn format_source(source: &str) -> Result<String, ProjectError> {
    syn::parse_file(source).map_err(|e| ProjectError::Handlers {
        path: PathBuf::from(GENERATED_DIR),
        message: format!("the generated code is not valid Rust: {e}"),
    })?;

    Ok(format::tidy(source))
}

/// Writes a generated file under `src/generated`, formatted ([`format_source`]).
///
/// # Arguments
///
/// * `project` - The project.
/// * `rel` - The path relative to the project; it must be inside `src/generated`.
/// * `contents` - The Rust source to write.
///
/// # Returns
///
/// `Ok(())` once the file is written.
///
/// # Errors
///
/// [`ProjectError::Ownership`] if `rel` is outside `src/generated` (checked before
/// formatting), or the errors of [`format_source`] and [`Project::write_generated`].
pub fn write_generated(
    project: &Project,
    rel: impl AsRef<Path>,
    contents: &str,
) -> Result<(), ProjectError> {
    let rel = rel.as_ref();

    if project.ownership(rel) != crate::Ownership::Generated {
        return Err(Project::refuse(
            rel,
            "only files under src/generated belong to Chassis",
        ));
    }

    project.write_generated(rel, &format_source(contents)?)
}

/// Creates `src/main.rs`, formatted, only if it does not exist.
///
/// # Arguments
///
/// * `project` - The project.
/// * `contents` - The Rust source to write.
///
/// # Returns
///
/// The path of the new file, relative to the project.
///
/// # Errors
///
/// [`ProjectError::Ownership`] if the file already exists (it is the developer's from then on),
/// or the errors of [`format_source`] and [`ProjectError::Io`] if the write fails.
pub fn create_main(project: &Project, contents: &str) -> Result<PathBuf, ProjectError> {
    let rel = PathBuf::from(MAIN_FILE);

    if project.storage().exists(&rel) {
        return Err(Project::refuse(
            &rel,
            "the file exists and belongs to the developer",
        ));
    }

    project.write(&rel, format_source(contents)?.as_bytes())?;

    Ok(rel)
}

/// Finds the handler file of a form that already exists.
///
/// # Arguments
///
/// * `project` - The project.
/// * `form` - The form's name in the resource file.
///
/// # Returns
///
/// The handler file, relative to the project.
///
/// # Errors
///
/// [`ProjectError::Ownership`] if the project has no such form, or its handler file does not
/// exist yet (create it with [`Project::create_stub`]).
fn handler_file(project: &Project, form: &str) -> Result<PathBuf, ProjectError> {
    let rel = project
        .forms()
        .iter()
        .find(|f| f.name == form)
        .map(|f| f.handler_file.clone())
        .ok_or_else(|| Project::refuse(Path::new(HANDLERS_DIR), "the project has no such form"))?;

    if !project.has_file(&rel) {
        return Err(Project::refuse(
            &rel,
            "the handler file does not exist; create it with create_stub first",
        ));
    }

    Ok(rel)
}

/// Reads a handler file.
///
/// # Arguments
///
/// * `project` - The project.
/// * `rel` - The handler file, relative to the project.
///
/// # Returns
///
/// The file's text.
///
/// # Errors
///
/// [`ProjectError::Io`] if it cannot be read.
fn read_handler_file(project: &Project, rel: &Path) -> Result<String, ProjectError> {
    project
        .storage()
        .read_to_string(rel)
        .map_err(|e| ProjectError::Io {
            path: rel.to_path_buf(),
            message: e.to_string(),
        })
}

/// Appends a handler stub to a form's handler file, leaving every existing byte as it was.
///
/// # Arguments
///
/// * `project` - The project, which is reloaded afterwards.
/// * `form` - The form's name in the resource file.
/// * `stub` - Source holding exactly one function, such as
///   `pub fn on_save(window: &mut Window) {}`.
///
/// # Returns
///
/// The name of the inserted function.
///
/// # Errors
///
/// [`ProjectError::Ownership`] if the form or its handler file is missing, or the file already
/// has a function of that name (the developer's is kept);  [`ProjectError::Handlers`] if `stub`
/// is not exactly one function or the file would no longer parse.
pub fn insert_handler_stub(
    project: &mut Project,
    form: &str,
    stub: &str,
) -> Result<String, ProjectError> {
    let rel = handler_file(project, form)?;
    let existing = read_handler_file(project, &rel)?;
    let mut found = handlers::parse_functions(stub, &rel)?;

    if found.len() != 1 {
        return Err(ProjectError::Handlers {
            path: rel,
            message: "a stub must be exactly one function".to_string(),
        });
    }

    let (name, _, _) = found.remove(0);

    if handlers::function_name_range(&existing, &rel, &name)?.is_some() {
        return Err(Project::refuse(
            &rel,
            &format!("the file already has a function named `{name}`"),
        ));
    }

    let mut updated = existing;

    if !updated.ends_with('\n') && !updated.is_empty() {
        updated.push('\n');
    }

    if !updated.is_empty() {
        updated.push('\n');
    }

    updated.push_str(stub.trim_end());
    updated.push('\n');
    handlers::parse_functions(&updated, &rel)?;
    project.write(&rel, updated.as_bytes())?;
    project.reload_handlers()?;

    Ok(name)
}

/// Renames a handler in its signature, changing only the bytes of the name.
///
/// The body is never touched, so a call to the old name inside it (a recursive call, say) is the
/// developer's to update.
///
/// # Arguments
///
/// * `project` - The project, which is reloaded afterwards.
/// * `form` - The form's name in the resource file.
/// * `old` - The handler's current name.
/// * `new` - The new name, a valid Rust identifier.
///
/// # Returns
///
/// `Ok(())` once the file is written.
///
/// # Errors
///
/// [`ProjectError::Ownership`] if the form, its file, or the handler `old` is missing, or `new`
/// is already used; [`ProjectError::Handlers`] if `new` is not an identifier that keeps the file
/// valid Rust.
pub fn rename_handler(
    project: &mut Project,
    form: &str,
    old: &str,
    new: &str,
) -> Result<(), ProjectError> {
    let rel = handler_file(project, form)?;
    let source = read_handler_file(project, &rel)?;
    let valid = new
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && new.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');

    if !valid || new == "_" || KEYWORDS.contains(&new) {
        return Err(ProjectError::Handlers {
            path: rel,
            message: format!("`{new}` is not a valid function name"),
        });
    }

    let range = handlers::function_name_range(&source, &rel, old)?
        .ok_or_else(|| Project::refuse(&rel, &format!("there is no function named `{old}`")))?;

    if old != new && handlers::function_name_range(&source, &rel, new)?.is_some() {
        return Err(Project::refuse(
            &rel,
            &format!("the file already has a function named `{new}`"),
        ));
    }

    let updated = format!("{}{new}{}", &source[..range.start], &source[range.end..]);

    // Parse the result before writing, so a name that breaks the file is refused.
    handlers::parse_functions(&updated, &rel)?;
    project.write(&rel, updated.as_bytes())?;
    project.reload_handlers()
}
