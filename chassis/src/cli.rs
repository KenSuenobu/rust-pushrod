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

//! # Command-line generator
//!
//! `chassis generate [project]` regenerates everything under `src/generated/` from the resource
//! file and the handler files, and `chassis check [project]` reports what is wrong without
//! writing anything.  Both use the same functions the designer uses ([`render`]), so a file
//! written here is byte for byte the file the designer writes.
//!
//! `check` finds three kinds of problem ([`ProblemKind`]) and exits non-zero if it finds any:
//!
//! * **Invalid**: a name that cannot become a Rust identifier, or a handler that cannot be wired
//!   (not `pub`, or it could mean two widgets or events).
//! * **Orphaned**: a function named `on_...` that matches no widget and event of its form, or a
//!   handler file for a form that does not exist.
//! * **Missing**: a generated file that does not exist or is out of date, so a handler is not
//!   wired (or a removed handler is still wired).  `chassis generate` fixes it.  Also a custom
//!   check with no `check_<name>` function: the wiring names it, so the build would stop.  Saving
//!   in Chassis adds a stub to fill in.
//!
//! `chassis import <file or folder> [project]` adds the forms of a file another tool saved, or
//! of every such file in a folder, to the project, saves it, and prints the
//! [report](crate::import::report) of what came across.
//!
//! `chassis package flatpak [project]` packages the project as a
//! [Flatpak](crate::package::flatpak), and `chassis doctor [project]` lists the Flatpak's
//! permissions and why each is there, writing nothing.
//!
//! `chassis --mcp-stdio <project>` opens the project in the Chassis window and serves MCP on
//! standard input and output, for an AI assistant's client that launches Chassis itself (see
//! [`assistant`](crate::assistant)).  The `chassis` command handles it, since it opens the
//! window; [`mcp_stdio_project`] finds the project on its command line.
//!
//! `check` also prints the forms' [accessibility and usability
//! problems](crate::designer::checks), one per line, as `accessibility: <form> ▸ <widget>:
//! <message>`.  They are warnings: they do not change the exit code, since a form may leave one
//! out on purpose.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use pushrod::form::codegen::generate_ids;
use pushrod::registry::WidgetRegistry;

use crate::codegen::wiring::{match_checks, match_handlers, wiring_path};
use crate::codegen::{format_source, write_generated};
use crate::designer::{checks, from_struct};
use crate::import::{ImportError, import_file};
use crate::package::flatpak::{self, Flatpak};
use crate::project::io::{handler_stub_text, save_project_with_code};
use crate::project::{CodeEdit, Project, ProjectError, form_module};

/// The exit code when everything is fine.
pub const EXIT_OK: i32 = 0;
/// The exit code when `check` found problems.
pub const EXIT_PROBLEMS: i32 = 1;
/// The exit code when the command line is wrong or the project cannot be loaded or written.
pub const EXIT_FAILURE: i32 = 2;

/// The command line of `chassis`.
#[derive(Debug, Parser)]
#[command(
    name = "chassis",
    about = "The Pushrod form designer's code generator",
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    /// Opens the project in the Chassis window and serves MCP on standard input and output,
    /// for an AI assistant's client that launches Chassis itself.
    #[arg(long, value_name = "PROJECT")]
    pub mcp_stdio: Option<PathBuf>,
    /// What to do.
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Returns the project of `chassis --mcp-stdio <project>`.
///
/// # Arguments
///
/// * `args` - The arguments, starting with the program name.
///
/// # Returns
///
/// The project's directory; `None` for any other command line.
pub fn mcp_stdio_project<I, T>(args: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    Cli::try_parse_from(args).ok()?.mcp_stdio
}

/// The subcommands of `chassis`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Regenerates `src/generated/` from the resource file and the handler files.
    Generate {
        /// The project directory, where `Cargo.toml` is.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Reports missing or orphaned handlers and invalid names, and warns of accessibility
    /// problems; exits non-zero on problems.
    Check {
        /// The project directory, where `Cargo.toml` is.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Lists the permissions of the project's Flatpak and why each is there, and what to look at
    /// before publishing.
    Doctor {
        /// The project directory, where `Cargo.toml` is.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Packages the project for its users.
    Package {
        /// What to build.
        format: PackageFormat,
        /// The project directory, where `Cargo.toml` is.
        #[arg(default_value = ".")]
        project: PathBuf,
        /// Writes the packaging files, and builds nothing.
        #[arg(long)]
        files_only: bool,
    },
    /// Imports the forms of a file another tool saved, or of every such file in a folder, and
    /// reports what came across.
    Import {
        /// The file, or the folder.
        source: PathBuf,
        /// The project directory, where `Cargo.toml` is.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
}

/// What `chassis package` builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PackageFormat {
    /// A Flatpak, for Linux.
    Flatpak,
}

/// The kind of a problem found by [`check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    /// A name or handler that cannot be turned into code.
    Invalid,
    /// A handler that matches nothing in its form.
    Orphaned,
    /// A generated file that does not exist or is out of date.
    Missing,
}

/// One problem found by [`check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// What kind of problem it is.
    pub kind: ProblemKind,
    /// The file it concerns, relative to the project, if one file is to blame.
    pub file: Option<PathBuf>,
    /// What is wrong, in one line.
    pub message: String,
}

impl std::fmt::Display for Problem {
    /// Writes `<kind>: <file>: <message>`, leaving out the file when there is none.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            ProblemKind::Invalid => "invalid",
            ProblemKind::Orphaned => "orphaned",
            ProblemKind::Missing => "missing",
        };

        match &self.file {
            Some(file) => write!(f, "{kind}: {}: {}", file.display(), self.message),
            None => write!(f, "{kind}: {}", self.message),
        }
    }
}

/// What `check` writes before each accessibility and usability warning.
pub const ACCESSIBILITY_PREFIX: &str = "accessibility: ";

/// The project-relative path of the generated ID constants.
pub const IDS_FILE: &str = "src/generated/ids.rs";
/// The project-relative path of the generated module list.
pub const MOD_FILE: &str = "src/generated/mod.rs";

/// Produces every generated file of a project, formatted, without writing any.
///
/// This is the one place that decides what `src/generated/` holds; the designer and the command
/// line both call it.
///
/// # Arguments
///
/// * `project` - The project.
/// * `registry` - The widget registry that knows each widget type's events.
///
/// # Returns
///
/// `(path relative to the project, contents)` for `ids.rs`, one `<form>_wiring.rs` per form,
/// `convert.rs` when a form has property bindings, `windows.rs` when the project settings name its windows (see
/// [`windows`](crate::project::windows)), the binding files, and `mod.rs`, in that order.
///
/// # Errors
///
/// [`ProjectError::Resources`] if the project has no resource file or the IDs cannot be
/// generated (a name that is not a usable Rust identifier), the errors of
/// [`match_handlers`], [`Project::window_plan`](crate::project::Project::window_plan), and
/// [`format_source`].
pub fn render(
    project: &Project,
    registry: &WidgetRegistry,
) -> Result<Vec<(PathBuf, String)>, ProjectError> {
    let file = project
        .resource_file()
        .ok_or_else(|| ProjectError::Resources {
            path: PathBuf::from("*.prsc"),
            message: "the project has no resource file".to_string(),
        })?;
    let ids = generate_ids(file).map_err(|e| ProjectError::Resources {
        path: project
            .resource_path()
            .map(PathBuf::from)
            .unwrap_or_default(),
        message: e.to_string(),
    })?;
    let mut out = vec![(PathBuf::from(IDS_FILE), format_source(&ids)?)];
    let mut modules = vec!["ids".to_string()];

    for form in project.forms() {
        let source = crate::codegen::wiring::generate_wiring(project, registry, &form.name)?;

        out.push((wiring_path(&form.name), format_source(&source)?));
        modules.push(format!("{}_wiring", form_module(&form.name)));
    }

    // The converters of the property bindings, when a form has any.
    if project
        .forms()
        .iter()
        .any(|form| crate::codegen::wiring::has_bindings(project, &form.name))
    {
        out.push((
            crate::inspector::bindings::convert_path(),
            format_source(&crate::inspector::bindings::convert_source())?,
        ));
        modules.push(crate::inspector::bindings::CONVERT_MODULE.to_string());
    }

    // What the handlers of the Events tab's common actions call, when a form's code uses it.
    if crate::inspector::behaviors::uses_common_actions(project) {
        let include = crate::project::windows::include_path(project);
        let source = crate::inspector::behaviors::common_actions_source(file, &include)
            .ok_or_else(|| ProjectError::Resources {
                path: PathBuf::from(crate::inspector::behaviors::MODULE_FILE),
                message: "a form's name is not a usable Rust identifier".to_string(),
            })?;

        out.push((
            crate::inspector::behaviors::module_path(),
            format_source(&source)?,
        ));
        modules.push(crate::inspector::behaviors::MODULE.to_string());
    }

    // The windows, when the project settings name them.
    if let Some(source) = crate::project::windows::windows_source(project)? {
        out.push((
            crate::project::windows::windows_path(),
            format_source(&source)?,
        ));
        modules.push("windows".to_string());
    }

    // The forms made from structs, bound to them.
    let bindings = project.bindings();
    let structs = if bindings.is_empty() {
        Vec::new()
    } else {
        from_struct::scan(project.storage().as_ref(), &project.package().name)
    };

    for (&id, path) in &bindings {
        let Some(form) = file.form_by_id(id) else {
            continue;
        };
        let info = structs.iter().find(|s| &s.path == path);
        let source = from_struct::binding_source(file, &form.name, id, path, info);

        out.push((
            from_struct::binding_path(&form.name),
            format_source(&source)?,
        ));
        modules.push(format!("{}_binding", form_module(&form.name)));
    }

    modules.sort();

    let list: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
    let text =
        format!("// Generated by Chassis.  Do not edit: this file is rewritten in full.\n\n{list}");

    out.push((PathBuf::from(MOD_FILE), format_source(&text)?));

    Ok(out)
}

/// Regenerates `src/generated/` and removes nothing.
///
/// # Arguments
///
/// * `project` - The project.
/// * `registry` - The widget registry.
///
/// # Returns
///
/// The paths written, relative to the project.
///
/// # Errors
///
/// The errors of [`render`] and [`write_generated`]; nothing is written if [`render`] fails.
pub fn generate(
    project: &Project,
    registry: &WidgetRegistry,
) -> Result<Vec<PathBuf>, ProjectError> {
    let files = render(project, registry)?;
    let mut written = Vec::new();

    for (rel, text) in files {
        write_generated(project, &rel, &text)?;
        written.push(rel);
    }

    Ok(written)
}

/// Checks a project and reports every problem, writing nothing.
///
/// # Arguments
///
/// * `project` - The project.
/// * `registry` - The widget registry.
///
/// # Returns
///
/// The problems, in the order found; empty if the project is sound.
pub fn check(project: &Project, registry: &WidgetRegistry) -> Vec<Problem> {
    let mut problems = Vec::new();

    if project.resource_file().is_none() {
        problems.push(Problem {
            kind: ProblemKind::Invalid,
            file: None,
            message: "the project has no resource file".to_string(),
        });

        return problems;
    }

    // Orphaned handler files: functions in a file no form owns.
    let mut seen = HashSet::new();

    for h in project.handlers().iter().filter(|h| h.form.is_none()) {
        if seen.insert(h.file.clone()) {
            problems.push(Problem {
                kind: ProblemKind::Orphaned,
                file: Some(h.file.clone()),
                message: "the file belongs to no form of the resource file".to_string(),
            });
        }
    }

    // Per form: unusable handlers, and `on_` functions that match nothing.
    for form in project.forms() {
        match match_handlers(project, registry, &form.name) {
            Ok(wired) => {
                let wired: HashSet<&str> = wired.iter().map(|w| w.handler.as_str()).collect();

                for h in project.handlers_for(&form.name) {
                    if h.name.starts_with("on_") && !wired.contains(h.name.as_str()) {
                        problems.push(Problem {
                            kind: ProblemKind::Orphaned,
                            file: Some(h.file.clone()),
                            message: format!(
                                "line {}: `{}` matches no widget and event of `{}`",
                                h.line, h.name, form.name
                            ),
                        });
                    }
                }
            }
            Err(e) => problems.push(Problem {
                kind: ProblemKind::Invalid,
                file: Some(form.handler_file.clone()),
                message: e.to_string(),
            }),
        }

        // Custom checks with no function: the wiring names them, so the build would stop.
        match match_checks(project, &form.name) {
            Ok(checks) => {
                for check in checks {
                    if !project
                        .handlers_for(&form.name)
                        .any(|h| h.name == check.function)
                    {
                        problems.push(Problem {
                            kind: ProblemKind::Missing,
                            file: Some(form.handler_file.clone()),
                            message: format!(
                                "`{}` for the custom check {:?} of `{}` does not exist; save the project in Chassis to add it",
                                check.function, check.name, form.name
                            ),
                        });
                    }
                }
            }
            Err(e) => problems.push(Problem {
                kind: ProblemKind::Invalid,
                file: Some(form.handler_file.clone()),
                message: e.to_string(),
            }),
        }
    }

    // Names, then generated files that are absent or stale.  Skipped when anything above made
    // the output impossible, since the same error would be reported twice.
    match render(project, registry) {
        Ok(files) => {
            for (rel, text) in files {
                match project.storage().read_to_string(&rel) {
                    Ok(on_disk) if on_disk == text => {}
                    Ok(_) => problems.push(Problem {
                        kind: ProblemKind::Missing,
                        file: Some(rel),
                        message: "out of date; run `chassis generate`".to_string(),
                    }),
                    Err(_) => problems.push(Problem {
                        kind: ProblemKind::Missing,
                        file: Some(rel),
                        message: "does not exist; run `chassis generate`".to_string(),
                    }),
                }
            }
        }
        Err(ProjectError::Resources { message, .. }) => problems.push(Problem {
            kind: ProblemKind::Invalid,
            file: None,
            message,
        }),
        Err(_) if problems.iter().any(|p| p.kind == ProblemKind::Invalid) => {}
        Err(e) => problems.push(Problem {
            kind: ProblemKind::Invalid,
            file: None,
            message: e.to_string(),
        }),
    }

    problems
}

/// Imports the forms of a file, or of every file in a folder a reader takes, into a project.
///
/// Every file is converted first and the project is saved once.  A project whose code cannot be
/// generated as it is now is refused before anything is written.  When only the new forms stop the
/// code from being generated, they are saved already, and the message says so.  A damaged file is
/// reported and the others go on.
///
/// # Arguments
///
/// * `project` - The project.
/// * `source` - The file or folder.
/// * `registry` - The widget registry.
/// * `out` - Where the reports go.
/// * `err` - Where errors go.
///
/// # Returns
///
/// The exit code: [`EXIT_OK`], [`EXIT_PROBLEMS`] when some files could not be imported, or
/// [`EXIT_FAILURE`] when none could, the project could not be saved, or its code could not be
/// generated.
fn import(
    project: &mut Project,
    source: &Path,
    registry: &WidgetRegistry,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // storage-check: allow (the source is where the user said, outside the project)
    let files = if source.is_dir() {
        crate::import::files_in(source)
    } else {
        Ok(vec![source.to_path_buf()])
    };
    let files = match files {
        Ok(files) if files.is_empty() => {
            let _ = writeln!(
                err,
                "{}: it has no file to import ({})",
                source.display(),
                crate::import::file_filter()
            );
            return EXIT_FAILURE;
        }
        Ok(files) => files,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return EXIT_FAILURE;
        }
    };
    let Some(mut file) = project.resource_file().cloned() else {
        let _ = writeln!(err, "the project has no resource file");
        return EXIT_FAILURE;
    };
    let mut edits = Vec::new();
    let mut reports = Vec::new();
    let mut failed = false;

    for path in &files {
        let imported = import_file(path, &file, registry, &|id, name| {
            project
                .read_code(id, name)
                .map(|code| code.unwrap_or_else(|| handler_stub_text(name)))
                .map_err(|e| e.to_string())
        });
        let read = imported.and_then(|imported| {
            let mut code = Vec::new();

            for form in &imported.forms {
                if let Some(text) = &form.code {
                    code.push(CodeEdit {
                        form: form.id,
                        original: project
                            .read_code(form.id, &form.name)
                            .map_err(|e| ImportError(e.to_string()))?,
                        text: text.clone(),
                    });
                }
            }

            Ok((imported, code))
        });

        match read {
            Ok((imported, code)) => {
                file = imported.file;
                edits.extend(code);
                reports.push((path, imported.report));
            }
            Err(e) => {
                failed = true;
                let _ = writeln!(err, "{e}");
            }
        }
    }

    if reports.is_empty() {
        return EXIT_FAILURE;
    }

    // Saving writes the forms before it generates the code, so a project that cannot be
    // generated is refused first.
    if let Err(e) = render(project, registry) {
        let _ = writeln!(err, "nothing was imported: {e}");
        return EXIT_FAILURE;
    }

    let forms_before = project.forms().len();
    let saved = save_project_with_code(project, file, &edits, registry);

    if let Err(e) = &saved {
        if project.forms().len() == forms_before {
            let _ = writeln!(err, "the forms were not added to the project: {e}");
            return EXIT_FAILURE;
        }

        let _ = writeln!(
            err,
            "the forms were imported, but the code was not generated: {e}; fix it, then run `chassis generate`"
        );
    }

    for (path, report) in reports {
        let _ = writeln!(out, "{}: {}", path.display(), report.summary());

        for (text, _) in report.rows() {
            let _ = writeln!(out, "  {text}");
        }
    }

    if saved.is_err() {
        EXIT_FAILURE
    } else if failed {
        EXIT_PROBLEMS
    } else {
        EXIT_OK
    }
}

/// Prints a Flatpak's permissions, and its warnings with the errors.
///
/// # Arguments
///
/// * `flatpak` - The Flatpak.
/// * `out` - Where the permissions go.
/// * `err` - Where the warnings go.
fn print_report(flatpak: &Flatpak, out: &mut dyn Write, err: &mut dyn Write) {
    for (line, warning) in flatpak.report() {
        let _ = if warning {
            writeln!(err, "{line}")
        } else {
            writeln!(out, "{line}")
        };
    }
}

/// Lists the permissions of a project's Flatpak, writing nothing to the project.
///
/// # Arguments
///
/// * `project` - The project.
/// * `out` - Where the permissions go.
/// * `err` - Where warnings and errors go.
///
/// # Returns
///
/// The exit code: [`EXIT_OK`], also with warnings, or [`EXIT_PROBLEMS`] when the project cannot
/// be packaged as it is.
fn doctor(project: &Project, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match flatpak::prepare(project) {
        Ok(flatpak) => {
            print_report(&flatpak, out, err);
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "{e}");
            EXIT_PROBLEMS
        }
    }
}

/// Packages a project as a Flatpak.  The programs that build it print to the terminal.
///
/// # Arguments
///
/// * `project` - The project.
/// * `files_only` - Whether to stop once the packaging files are written.
/// * `out` - Where the permissions and the progress go.
/// * `err` - Where warnings and errors go.
///
/// # Returns
///
/// The exit code: [`EXIT_OK`], or [`EXIT_FAILURE`] when the project cannot be packaged as it is or
/// a program fails.
fn package_flatpak(
    project: &Project,
    files_only: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let ready = flatpak::prepare(project)
        .and_then(|flatpak| flatpak.write(project).map(|written| (flatpak, written)));
    let (flatpak, written) = match ready {
        Ok(ready) => ready,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return EXIT_FAILURE;
        }
    };

    print_report(&flatpak, out, err);

    for file in written {
        let _ = writeln!(out, "wrote {}", file.display());
    }

    if files_only {
        return EXIT_OK;
    }

    for step in flatpak.steps() {
        let _ = writeln!(out, "{step}");
        let _ = out.flush();
        let status = std::process::Command::new(&step.program)
            .args(&step.arguments)
            .current_dir(project.root())
            .status();

        match status {
            Ok(status) if status.success() => {}
            Ok(_) => {
                let _ = writeln!(err, "{} failed", step.program);
                return EXIT_FAILURE;
            }
            Err(error) => {
                let _ = writeln!(err, "{}", step.not_started(&error));
                return EXIT_FAILURE;
            }
        }
    }

    let _ = writeln!(out, "built {}", flatpak.bundle().display());

    EXIT_OK
}

/// What a subcommand does with the project once it is loaded.
enum Task {
    /// Regenerates the code.
    Generate,
    /// Reports what is wrong.
    Check,
    /// Imports the forms of a file or folder.
    Import(PathBuf),
    /// Lists the Flatpak's permissions.
    Doctor,
    /// Packages the project; only writes the files when `files_only`.
    Package {
        /// What to build.
        format: PackageFormat,
        /// Whether to build nothing.
        files_only: bool,
    },
}

/// Runs the command line.
///
/// # Arguments
///
/// * `args` - The arguments, starting with the program name.
/// * `registry` - The widget registry.
/// * `out` - Where normal output goes.
/// * `err` - Where errors and problems go.
///
/// # Returns
///
/// The exit code: [`EXIT_OK`], [`EXIT_PROBLEMS`] (`check` found problems, or `import` could
/// not read some files, or `doctor` found the project cannot be packaged), or [`EXIT_FAILURE`]
/// (bad arguments, or the project could not be loaded or written).  `--help` prints to `out`
/// and returns [`EXIT_OK`].
pub fn run<I, T>(
    args: I,
    registry: &WidgetRegistry,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => {
            let _ = write!(out, "{e}");
            return EXIT_OK;
        }
        Err(e) => {
            let _ = write!(err, "{e}");
            return EXIT_FAILURE;
        }
    };
    let (dir, task) = match cli.command {
        Some(Command::Generate { project }) => (project, Task::Generate),
        Some(Command::Check { project }) => (project, Task::Check),
        Some(Command::Import { source, project }) => (project, Task::Import(source)),
        Some(Command::Doctor { project }) => (project, Task::Doctor),
        Some(Command::Package {
            format,
            project,
            files_only,
        }) => (project, Task::Package { format, files_only }),
        None if cli.mcp_stdio.is_some() => {
            let _ = writeln!(
                err,
                "--mcp-stdio opens the Chassis window: run it with the chassis command"
            );
            return EXIT_FAILURE;
        }
        None => {
            let _ = writeln!(
                err,
                "chassis: name a subcommand (generate, check, import, doctor, or package), or \
                 --mcp-stdio <project>; see chassis --help"
            );
            return EXIT_FAILURE;
        }
    };
    let mut project = match Project::load(&dir) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return EXIT_FAILURE;
        }
    };

    match task {
        Task::Import(source) => return import(&mut project, &source, registry, out, err),
        Task::Doctor => return doctor(&project, out, err),
        Task::Package {
            format: PackageFormat::Flatpak,
            files_only,
        } => return package_flatpak(&project, files_only, out, err),
        Task::Generate | Task::Check => {}
    }

    if matches!(task, Task::Check) {
        let problems = check(&project, registry);

        for p in &problems {
            let _ = writeln!(err, "{p}");
        }

        // Warnings only: they do not change the exit code.
        for warning in checks::check_project(&project, registry) {
            let _ = writeln!(err, "{ACCESSIBILITY_PREFIX}{warning}");
        }

        if problems.is_empty() {
            let _ = writeln!(out, "ok");
            return EXIT_OK;
        }

        let _ = writeln!(err, "{} problem(s)", problems.len());

        return EXIT_PROBLEMS;
    }

    match generate(&project, registry) {
        Ok(files) => {
            for f in files {
                let _ = writeln!(out, "wrote {}", f.display());
            }

            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "{e}");
            EXIT_FAILURE
        }
    }
}
