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

//! # New, open, and save
//!
//! [`new_project`] creates a project that builds and runs (an empty form) without edits:
//!
//! | File | What it holds |
//! |---|---|
//! | `Cargo.toml` | the crate, its Pushrod dependencies, and `[package.metadata.chassis] resources` |
//! | `<crate>.prsc` | the resource file, with one empty form, [`FIRST_FORM`] |
//! | `src/main.rs` | loads the resource file, opens the first form, and runs the window |
//! | `src/forms/mod.rs`, `src/forms/main_window.rs` | the developer's handler modules |
//! | `src/generated/` | the generated IDs and wiring |
//!
//! A project created inside another Cargo workspace, such as a checkout of Pushrod, gets an empty
//! `[workspace]` table, or Cargo would refuse to build it; see [`in_foreign_workspace`].
//!
//! [`open_project`] loads a project from its folder or its `Cargo.toml`, and [`save_project`]
//! writes the resource file and regenerates `src/generated/`.  [`new_project_in`] creates a
//! project in any [`ProjectStorage`], such as memory in the browser.
//!
//! ```mermaid
//! flowchart LR
//!     new[new_project] --> files[Cargo.toml, .prsc, main.rs, forms]
//!     files --> generate[cli::generate]
//!     open[open_project] --> load[Project::load]
//!     save[save_project] --> write[Project::save_resources]
//!     write --> generate
//! ```

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use pushrod::form::{FormFile, ObjectRecord};
use pushrod::registry::WidgetRegistry;
use toml_edit::DocumentMut;

use super::code_files::CodeEdit;
use super::form_files::{form_changes, stale_wiring};
use super::storage::{FolderStorage, ProjectStorage};
use super::templates::Template;
use super::{HANDLERS_DIR, Project, ProjectError, form_module};
use crate::codegen::create_main;

/// The Pushrod release a new project depends on: the one Chassis is built with.
pub const PUSHROD_VERSION: &str = "1.2.3";

/// The name of the form a new project starts with.
pub const FIRST_FORM: &str = "MainWindow";

/// The widget type of a new form's root.
pub const FORM_ROOT_TYPE: &str = "pushrod.panel";

/// The width of a new form, in pixels.
pub const FORM_WIDTH: u32 = 640;

/// The height of a new form, in pixels.
pub const FORM_HEIGHT: u32 = 480;

/// Turns a folder name into a Cargo package name, such as `My App` into `my-app`.
///
/// # Arguments
///
/// * `folder` - The folder's name.
///
/// # Returns
///
/// Lowercase letters, digits, and single dashes, starting with a letter; `None` if the name has
/// no letter or digit, or starts with a digit.
pub fn crate_name(folder: &str) -> Option<String> {
    let mut out = String::new();

    for c in folder.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }

    let out = out.trim_end_matches('-').to_string();

    out.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        .then_some(out)
}

/// Returns the `Cargo.toml` of a new project.
///
/// # Arguments
///
/// * `name` - The package name.
///
/// # Returns
///
/// The manifest text: the package, Pushrod dependencies at [`PUSHROD_VERSION`], both backends as
/// optional dependencies with the `sdl2` and `sdl3` features that choose one (SDL2 by default;
/// see [`backend`](crate::build::backend)), the `devtools` feature that is off by default (see
/// [`devtools`](super::devtools)), and the resource file `<name>.prsc`.
pub fn manifest_text(name: &str) -> String {
    format!(
        "[package]\n\
         name = \"{name}\"\n\
         version = \"0.1.0\"\n\
         edition = \"2024\"\n\
         \n\
         [dependencies]\n\
         pushrod = \"{PUSHROD_VERSION}\"\n\
         pushrod-widgets = \"{PUSHROD_VERSION}\"\n\
         pushrod-sdl2 = {{ version = \"{PUSHROD_VERSION}\", optional = true }}\n\
         pushrod-sdl3 = {{ version = \"{PUSHROD_VERSION}\", optional = true }}\n\
         \n\
         # The backend: Chassis's choice next to Run writes `default`.\n\
         [features]\n\
         default = [\"sdl2\"]\n\
         sdl2 = [\"dep:pushrod-sdl2\"]\n\
         sdl3 = [\"dep:pushrod-sdl3\"]\n\
         {devtools}\
         \n\
         [package.metadata.chassis]\n\
         resources = \"{name}.prsc\"\n",
        devtools = super::devtools::FEATURE_SOURCE,
    )
}

/// Returns the resource file of a new project: one empty form, [`FIRST_FORM`].
///
/// # Returns
///
/// The file, with a [`FORM_ROOT_TYPE`] root of [`FORM_WIDTH`] by [`FORM_HEIGHT`].
pub fn starter_resources() -> FormFile {
    let mut file = FormFile::new();
    let mut root = ObjectRecord::new(FORM_ROOT_TYPE);

    root.width = FORM_WIDTH;
    root.height = FORM_HEIGHT;

    let root = file.add_object(None, root);

    file.add_form(FIRST_FORM, root);
    file
}

/// Returns the `src/main.rs` of a new project.
///
/// # Arguments
///
/// * `name` - The package name, used as the window title and to find `<name>.prsc`.
///
/// # Returns
///
/// Source that starts the devtools agent in debug builds with the `devtools` feature (see
/// [`devtools`](super::devtools)), loads the resource file, opens [`FIRST_FORM`] with its
/// wiring, and runs the window until it is closed.  A form whose root has no color is given the
/// designer's [`FORM_BACKGROUND`](crate::designer::surface::FORM_BACKGROUND), so the form looks
/// the same at run time as on the design surface.
pub fn main_text(name: &str) -> String {
    let module = form_module(FIRST_FORM);
    let background = crate::designer::surface::FORM_BACKGROUND;
    let (red, green, blue) = (background.r, background.g, background.b);

    format!(
        r#"//! `{name}`: a Pushrod application made with Chassis.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
mod generated;

use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::size;

{select}

use backend::WindowSettings;

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {{}}

/// The resource file, built into the program.
const RESOURCES: &[u8] = include_bytes!("../{name}.prsc");

{loader}
/// Loads the resource file, opens the `{FIRST_FORM}` form, and runs until the window is closed.
fn main() {{
{devtools}    let file = match resource_file() {{
        Ok(file) => file,
        Err(error) => {{
            eprintln!("{name}.prsc: {{error}}");
            std::process::exit(1);
        }}
    }};
    let window = size({FORM_WIDTH}, {FORM_HEIGHT});
    let mut engine: Engine<AppState> = Engine::new(window, 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = match engine.load_form(&file, "{FIRST_FORM}") {{
        Ok(form) => form,
        Err(error) => {{
            eprintln!("{FIRST_FORM}: {{error}}");
            std::process::exit(1);
        }}
    }};

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {{
        root.set_color(pushrod::color::Color::RGB({red}, {green}, {blue}));
    }}

    generated::{module}_wiring::wire(&mut engine, &form);

    if let Err(error) = backend::run(engine, WindowSettings::new("{name}", window), AppState::default()) {{
        eprintln!("{{error}}");
        std::process::exit(1);
    }}
}}
"#,
        select = crate::build::backend::SELECT_SOURCE.trim_end(),
        devtools = super::devtools::START_SOURCE,
        loader = super::devtools::loader_source(&format!("{name}.prsc")),
    )
}

/// Returns the starter handler file of a form.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// A module comment only; Chassis adds a function for each event the developer handles.
pub fn handler_stub_text(form: &str) -> String {
    format!(
        "//! The handlers of the `{form}` form.  Chassis adds a function here for each event you\n\
         //! handle, and never changes what you write inside one.\n"
    )
}

/// Returns `src/forms/mod.rs`, declaring each form's handler module.
///
/// # Arguments
///
/// * `forms` - The forms' names.
///
/// # Returns
///
/// One `pub mod <form module>;` per form.
pub fn forms_mod_text(forms: &[&str]) -> String {
    let mut out = "//! The handler modules, one per form.\n\n".to_string();

    for form in forms {
        out.push_str(&format!("pub mod {};\n", form_module(form)));
    }

    out
}

/// Builds an I/O error for a path.
///
/// # Arguments
///
/// * `path` - The path involved.
/// * `message` - What went wrong.
///
/// # Returns
///
/// The error.
fn io_error(path: &Path, message: impl Into<String>) -> ProjectError {
    ProjectError::Io {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

/// The table that makes a new project its own Cargo workspace.
const OWN_WORKSPACE: &str = "\n\
    # This project is inside the folder of another Cargo workspace that does not list it.\n\
    # To add it to that workspace's members, remove this table.\n\
    [workspace]\n";

/// Returns whether a folder is inside a Cargo workspace that does not list it as a member.
/// Cargo refuses to build a package there unless the package has a `[workspace]` table.
///
/// The nearest `Cargo.toml` above the folder with a `[workspace]` table decides, as it does for
/// Cargo.  Its `members` may use the wildcards `*`, `?`, and `**`.
///
/// # Arguments
///
/// * `dir` - The folder, which must exist.
///
/// # Returns
///
/// `true` if a workspace above the folder does not list it; `false` if one does, or if there is
/// none.
pub fn in_foreign_workspace(dir: &Path) -> bool {
    // Cargo looks from the folder's real location, whatever links led to it.
    // storage-check: allow (the folders above the project are not the project's)
    let Ok(dir) = dir.canonicalize() else {
        return false;
    };

    for root in dir.ancestors().skip(1) {
        let Some(manifest) = FolderStorage::new(root)
            .read_to_string(Path::new("Cargo.toml"))
            .ok()
            .and_then(|text| text.parse::<DocumentMut>().ok())
        else {
            continue;
        };
        let Some(workspace) = manifest.get("workspace").and_then(|w| w.as_table_like()) else {
            continue;
        };
        let folder = components(dir.strip_prefix(root).unwrap_or(&dir));
        let listed = workspace
            .get("members")
            .and_then(|members| members.as_array())
            .is_some_and(|members| {
                members
                    .iter()
                    .filter_map(|member| member.as_str())
                    .any(|member| matches_path(&components(Path::new(member)), &folder))
            });

        return !listed;
    }

    false
}

/// Returns the folder of the Cargo workspace a package is a member of, when that folder is above
/// the package's own.  Cargo names the files of its messages from there.
///
/// The nearest `Cargo.toml` with a `[workspace]` table, from the package's folder upwards,
/// decides.
///
/// # Arguments
///
/// * `dir` - The package's folder, which must exist.
///
/// # Returns
///
/// The workspace's folder; `None` if the package is its own workspace, or in none.
pub(crate) fn workspace_root(dir: &Path) -> Option<PathBuf> {
    // Cargo looks from the folder's real location, whatever links led to it.
    // storage-check: allow (the folders above the project are not the project's)
    let dir = dir.canonicalize().ok()?;
    let root = dir.ancestors().find(|folder| {
        FolderStorage::new(folder)
            .read_to_string(Path::new("Cargo.toml"))
            .ok()
            .and_then(|text| text.parse::<DocumentMut>().ok())
            .is_some_and(|manifest| manifest.get("workspace").is_some())
    })?;

    (root != dir).then(|| root.to_path_buf())
}

/// Splits a relative path into the names of its folders, without any `.`.
fn components(path: &Path) -> Vec<String> {
    path.components()
        .filter(|part| *part != Component::CurDir)
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect()
}

/// Returns whether a path matches a workspace member's pattern, folder by folder.  `**` stands
/// for any number of folders.
fn matches_path(pattern: &[String], path: &[String]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (None, None) => true,
        (Some((first, rest)), _) if first == "**" => {
            matches_path(rest, path) || (!path.is_empty() && matches_path(pattern, &path[1..]))
        }
        (Some((first, rest)), Some((name, names))) => {
            matches_name(first, name) && matches_path(rest, names)
        }
        _ => false,
    }
}

/// Returns whether a folder's name matches a pattern, in which `*` stands for any text and `?`
/// for one character.
fn matches_name(pattern: &str, name: &str) -> bool {
    let mut rest = pattern.chars();
    let mut names = name.chars();

    match rest.next() {
        None => name.is_empty(),
        Some('*') => {
            matches_name(rest.as_str(), name)
                || (names.next().is_some() && matches_name(pattern, names.as_str()))
        }
        Some('?') => names.next().is_some() && matches_name(rest.as_str(), names.as_str()),
        Some(c) => names.next() == Some(c) && matches_name(rest.as_str(), names.as_str()),
    }
}

/// Creates a project in a new or empty folder.  The package is named after the folder.  Inside a
/// Cargo workspace that does not list the folder, the project becomes a workspace of its own, so
/// that it builds (see [`in_foreign_workspace`]).
///
/// # Arguments
///
/// * `dir` - The project folder; it is created if missing, and must be empty if it exists.
/// * `registry` - The widget registry, to generate the wiring.
///
/// # Returns
///
/// The new project, loaded from disk.
///
/// # Errors
///
/// [`ProjectError::Io`] if the folder is not empty, its name cannot be a package name, or a file
/// cannot be written; and the errors of [`Project::load`], [`create_main`], and
/// [`crate::cli::generate`].
pub fn new_project(
    dir: impl AsRef<Path>,
    registry: &WidgetRegistry,
) -> Result<Project, ProjectError> {
    new_project_from(dir, registry, Template::Empty)
}

/// Creates a project from a [`Template`], in a new or empty folder.  Everything else is as
/// [`new_project`]: the package is named after the folder, and the project builds and runs
/// without edits.
///
/// # Arguments
///
/// * `dir` - The project folder; it is created if missing, and must be empty if it exists.
/// * `registry` - The widget registry, to generate the wiring.
/// * `template` - The starting point.
///
/// # Returns
///
/// The new project, loaded from disk.
///
/// # Errors
///
/// The errors of [`new_project`].
pub fn new_project_from(
    dir: impl AsRef<Path>,
    registry: &WidgetRegistry,
    template: Template,
) -> Result<Project, ProjectError> {
    let dir = dir.as_ref();
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let name = crate_name(folder).ok_or_else(|| {
        io_error(
            dir,
            "a project folder's name must start with a letter, so it can name the crate",
        )
    })?;

    let storage = FolderStorage::new(dir);

    match storage.is_empty() {
        Ok(true) => {}
        Ok(false) => return Err(io_error(dir, "the folder is not empty")),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(io_error(dir, e.to_string())),
    }

    storage.create().map_err(|e| io_error(dir, e.to_string()))?;

    let own_workspace = in_foreign_workspace(dir);

    new_project_in(Arc::new(storage), &name, own_workspace, registry, template)
}

/// Creates a project from a [`Template`] in any storage, such as memory in the browser.  The
/// project builds and runs without edits, as with [`new_project_from`].
///
/// # Arguments
///
/// * `storage` - Where the project's files go; it must hold no files.
/// * `name` - The package name; it must already be one (see [`crate_name`]).
/// * `own_workspace` - Whether to give `Cargo.toml` an empty `[workspace]` table (see
///   [`in_foreign_workspace`]).
/// * `registry` - The widget registry, to generate the wiring.
/// * `template` - The starting point.
///
/// # Returns
///
/// The new project, loaded from the storage.
///
/// # Errors
///
/// [`ProjectError::Io`] if the storage holds files, `name` is not a package name, or a file
/// cannot be written; and the errors of [`Project::load_from`], [`create_main`], and
/// [`crate::cli::generate`].
pub fn new_project_in(
    storage: Arc<dyn ProjectStorage>,
    name: &str,
    own_workspace: bool,
    registry: &WidgetRegistry,
    template: Template,
) -> Result<Project, ProjectError> {
    let root = storage.root().to_path_buf();

    if crate_name(name).as_deref() != Some(name) {
        return Err(io_error(&root, format!("`{name}` cannot name a crate")));
    }

    let existing = storage
        .files()
        .map_err(|e| io_error(&root, e.to_string()))?;

    if !existing.is_empty() {
        return Err(io_error(&root, "the folder is not empty"));
    }

    let manifest = Path::new("Cargo.toml");
    let mut text = manifest_text(name);

    text.push_str(&template.settings());

    if own_workspace {
        text.push_str(OWN_WORKSPACE);
    }

    storage
        .write(manifest, text.as_bytes())
        .map_err(|e| io_error(&root.join(manifest), e.to_string()))?;

    let resources = PathBuf::from(format!("{name}.prsc"));
    let bytes = template
        .resources()
        .to_bytes()
        .map_err(|e| io_error(&root.join(&resources), e.to_string()))?;

    storage
        .write(&resources, &bytes)
        .map_err(|e| io_error(&root.join(&resources), e.to_string()))?;

    let mut project = Project::load_from(storage)?;

    let forms = template.forms();

    create_main(&project, &template.main_text(name))?;
    project.write(
        &Path::new(HANDLERS_DIR).join("mod.rs"),
        forms_mod_text(&forms).as_bytes(),
    )?;

    for form in forms {
        let stub = template
            .handlers(form)
            .map_or_else(|| handler_stub_text(form), str::to_string);

        project.create_stub(form, &stub)?;
    }

    crate::cli::generate(&project, registry)?;

    Ok(project)
}

/// Finds the project folder of a path the user chose.
///
/// # Arguments
///
/// * `path` - The project folder, or its `Cargo.toml`.
///
/// # Returns
///
/// The folder.
pub fn project_dir(path: &Path) -> PathBuf {
    if path.file_name().is_some_and(|n| n == "Cargo.toml") {
        path.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        path.to_path_buf()
    }
}

/// Opens a project.
///
/// # Arguments
///
/// * `path` - The project folder, or its `Cargo.toml` (as the file chooser returns it).
///
/// # Returns
///
/// The loaded project.
///
/// # Errors
///
/// The errors of [`Project::load`].
pub fn open_project(path: impl AsRef<Path>) -> Result<Project, ProjectError> {
    Project::load(project_dir(path.as_ref()))
}

/// Saves a project with no handler code to write; see [`save_project_with_code`].
///
/// # Arguments
///
/// * `project` - The project.
/// * `file` - The resource file's new contents.
/// * `registry` - The widget registry, to generate the wiring.
///
/// # Returns
///
/// The generated files written, relative to the project.
///
/// # Errors
///
/// The errors of [`save_project_with_code`].
pub fn save_project(
    project: &mut Project,
    file: FormFile,
    registry: &WidgetRegistry,
) -> Result<Vec<PathBuf>, ProjectError> {
    save_project_with_code(project, file, &[], registry)
}

/// Saves a project: writes the handler code edited in the Code tab and the resource file, adds a
/// function stub for each new custom check
/// ([`insert_check_stubs`](crate::codegen::wiring::insert_check_stubs)), and regenerates
/// `src/generated/`.  Nothing is written if any of it cannot be saved as it is.  Forms renamed
/// or deleted since the last save bring their files along first (see
/// [`form_files`](super::form_files)): a renamed form's handler file, its `mod` line, and its
/// references in `src/main.rs` follow the new name, and wiring no longer generated is removed.
/// Every form derived from another is brought up to date with its base first
/// ([`inheritance::sync`](crate::designer::inheritance::sync)).
///
/// # Arguments
///
/// * `project` - The project.
/// * `file` - The resource file's new contents.
/// * `code` - The handler files the developer edited.
/// * `registry` - The widget registry, to generate the wiring.
///
/// # Returns
///
/// The generated files written, relative to the project.
///
/// # Errors
///
/// The errors of [`Project::check_code`], [`Project::save_resources`],
/// [`insert_check_stubs`](crate::codegen::wiring::insert_check_stubs), and
/// [`crate::cli::generate`].
pub fn save_project_with_code(
    project: &mut Project,
    file: FormFile,
    code: &[CodeEdit],
    registry: &WidgetRegistry,
) -> Result<Vec<PathBuf>, ProjectError> {
    let mut file = file;

    // Every derived form is saved up to date with its base.
    crate::designer::inheritance::sync(&mut file, None);

    let changes = project
        .resource_file()
        .map(|saved| form_changes(saved, &file))
        .unwrap_or_default();
    let stale = stale_wiring(&changes, &file);

    // The new file is checked before anything on disk changes.
    file.validate().map_err(|e| ProjectError::Resources {
        path: project
            .resource_path()
            .map(PathBuf::from)
            .unwrap_or_default(),
        message: e.to_string(),
    })?;

    // A form's files move first, so its code goes to the new name.
    let targets: Vec<(&CodeEdit, String)> = code
        .iter()
        .filter_map(|edit| {
            let form = file
                .form_by_id(edit.form)
                .or_else(|| project.resource_file()?.form_by_id(edit.form))?;

            Some((edit, form.name.clone()))
        })
        .collect();

    for (edit, form) in &targets {
        project.check_code(edit, form)?;
    }

    for (old, new) in &changes.renamed {
        project.rename_form_files(old, new)?;
    }

    for (edit, form) in targets {
        // Code edited under a form's old name still names its old ID module in its bindings.
        let text = changes.renamed.iter().filter(|(_, new)| *new == form).fold(
            edit.text.clone(),
            |text, (old, new)| {
                let (old, new) = (form_module(old), form_module(new));
                let text = crate::inspector::bindings::rename_module(&text, &old, &new);

                crate::inspector::behaviors::rename_module(&text, &old, &new)
            },
        );

        project.write_code(&form, &text)?;
    }

    project.save_resources(file)?;

    // A new custom check gets a function to fill in, as a chosen event gets a handler.
    let forms: Vec<String> = project.forms().iter().map(|f| f.name.clone()).collect();

    for form in &forms {
        crate::codegen::wiring::insert_check_stubs(project, form)?;
    }

    let written = crate::cli::generate(project, registry)?;

    for rel in stale {
        project.remove_generated(rel)?;
    }

    Ok(written)
}
