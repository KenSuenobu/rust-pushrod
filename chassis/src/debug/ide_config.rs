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

//! # The IDE's debug configurations
//!
//! [`write()`] writes the project's debug configurations for VS Code and for RustRover and the
//! other IntelliJ IDEs, and keeps them current.  It runs when a project opens and when **Run ▸
//! Debug Settings…** is accepted, and writes a file only when its contents change, so the files
//! don't churn in Git.
//!
//! **VS Code** reads `.vscode/launch.json`.  Chassis's entry is named `Chassis: <binary>` and
//! marked with `"chassisGenerated": true`; it is the only entry Chassis changes, so entries
//! written by hand stay as they are.  With CodeLLDB it builds with Cargo itself:
//!
//! ```json
//! {
//!   "type": "lldb",
//!   "request": "launch",
//!   "name": "Chassis: demo",
//!   "cargo": {
//!     "args": ["build", "--bin=demo", "--package=demo"],
//!     "filter": { "name": "demo", "kind": "bin" }
//!   },
//!   "args": ["--verbose"],
//!   "cwd": "${workspaceFolder}",
//!   "env": { "RUST_LOG": "debug" },
//!   "chassisGenerated": true
//! }
//! ```
//!
//! With `lldb-dap` it runs `target/debug/<binary>` after rust-analyzer's `rust: cargo build`
//! task.  In a project with the [`devtools`] feature, the CodeLLDB
//! entry's Cargo arguments and the IntelliJ command have
//! `--features=devtools,pushrod/devtools`, so the debugged application starts Pushrod's
//! devtools agent; the `lldb-dap` entry builds with rust-analyzer's task, which Chassis does
//! not write.  Both entries get `preRunCommands`, run by LLDB, while events have
//! [breakpoints](super::event_breakpoints).  `launch.json` may hold comments and trailing commas, as VS Code allows; a file that
//! still can't be read is left alone.
//!
//! **RustRover and the other IntelliJ IDEs** read the shared run configurations in
//! `.idea/runConfigurations/`.  Chassis writes `Chassis__<binary>.xml`, a configuration of the
//! Cargo command type (`run --package <package> --bin <binary> -- <arguments>`), and changes it
//! only while it is still named `Chassis: <binary>`.  When Git ignores the folder, the team
//! would not get it: [`Report::ignored`] says so, and [`share_with_git`] un-ignores it.
//!
//! ```mermaid
//! flowchart TD
//!     target[Target: binary and run settings] --> vscode{VS Code on?}
//!     vscode -->|yes| launch[Merge into .vscode/launch.json]
//!     launch --> same1{Changed?}
//!     same1 -->|yes| write1[Write]
//!     same1 -->|no| keep1[Leave the file]
//!     target --> idea{IntelliJ on?}
//!     idea -->|yes| own{File absent or Chassis's?}
//!     own -->|no| kept[Leave it: written by hand]
//!     own -->|yes| same2{Changed?}
//!     same2 -->|yes| write2[Write]
//!     same2 -->|no| keep2[Leave the file]
//! ```

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use toml_edit::DocumentMut;

use super::{DebugSettings, Debugger, event_breakpoints};
use crate::project::run::{RunSettings, join_words};
use crate::project::{Project, ProjectError, devtools, vcs};
use crate::web;

/// The property that marks the entries of `launch.json` Chassis wrote.
pub const MARKER: &str = "chassisGenerated";

/// VS Code's debug configurations, relative to the project.
pub const LAUNCH_JSON: &str = ".vscode/launch.json";

/// The folder of the IntelliJ IDEs' shared run configurations, relative to the project.
pub const RUN_CONFIGURATIONS: &str = ".idea/runConfigurations";

/// The project's `.gitignore`, which [`share_with_git`] changes.
const GITIGNORE: &str = ".gitignore";

/// The line of `.gitignore` that shares the run configurations.
const SHARE_LINE: &str = "!/.idea/runConfigurations/";

/// What the debug configurations start: the project's binary, and how it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The Cargo package's name.
    pub package: String,
    /// The binary's name: the first `[[bin]]` of `Cargo.toml`, or else the package's name.
    pub binary: String,
    /// The arguments, environment, and working directory.
    pub run: RunSettings,
    /// Whether the project has the `devtools` feature, which the configurations then build
    /// with, so the debugged application starts Pushrod's devtools agent (see
    /// [`devtools`]).
    pub devtools: bool,
}

impl Target {
    /// Reads the target of an open project from its `Cargo.toml`.
    ///
    /// # Arguments
    ///
    /// * `project` - The project.
    ///
    /// # Returns
    ///
    /// The target.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Io`] if `Cargo.toml` cannot be read, and [`ProjectError::Manifest`] as
    /// [`Target::from_manifest`].
    pub fn of(project: &Project) -> Result<Self, ProjectError> {
        Self::from_manifest(&project.read_string("Cargo.toml")?)
    }

    /// Reads the target from manifest text.
    ///
    /// # Arguments
    ///
    /// * `text` - The contents of a `Cargo.toml`.
    ///
    /// # Returns
    ///
    /// The target.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] as [`Package::parse`](crate::project::Package::parse).
    pub fn from_manifest(text: &str) -> Result<Self, ProjectError> {
        let package = crate::project::Package::parse(text)?;
        let doc: DocumentMut =
            text.parse()
                .map_err(|e: toml_edit::TomlError| ProjectError::Manifest {
                    message: e.to_string(),
                })?;
        let binary = doc
            .get("bin")
            .and_then(|bins| bins.as_array_of_tables())
            .and_then(|bins| bins.iter().find_map(|bin| bin.get("name")?.as_str()))
            .map_or_else(|| package.name.clone(), str::to_string);

        Ok(Self {
            package: package.name,
            binary,
            run: package.run,
            devtools: package.devtools,
        })
    }

    /// Returns the name the configurations have in the IDE.
    ///
    /// # Returns
    ///
    /// `Chassis: <binary>`.
    pub fn name(&self) -> String {
        format!("Chassis: {}", self.binary)
    }
}

/// Returns VS Code's debug configuration for a target.
///
/// # Arguments
///
/// * `target` - What it starts.
/// * `debugger` - The debugger it uses.
///
/// # Returns
///
/// The entry, marked with [`MARKER`].
pub fn launch_entry(target: &Target, debugger: Debugger) -> Value {
    let cwd = match &target.run.working_directory {
        Some(folder) => format!("${{workspaceFolder}}/{folder}"),
        None => "${workspaceFolder}".to_string(),
    };
    let mut entry = Map::new();

    match debugger {
        Debugger::CodeLldb => {
            entry.insert("type".into(), json!("lldb"));
            entry.insert("request".into(), json!("launch"));
            entry.insert("name".into(), json!(target.name()));
            entry.insert(
                "cargo".into(),
                json!({
                    "args": devtools::with_feature(
                        vec![
                            "build".to_string(),
                            format!("--bin={}", target.binary),
                            format!("--package={}", target.package),
                        ],
                        target.devtools,
                    ),
                    "filter": { "name": target.binary, "kind": "bin" },
                }),
            );
            entry.insert("args".into(), json!(target.run.arguments));
            entry.insert("cwd".into(), json!(cwd));

            let env: Map<String, Value> = target
                .run
                .environment
                .iter()
                .map(|(name, text)| (name.clone(), json!(text)))
                .collect();

            entry.insert("env".into(), Value::Object(env));
        }
        Debugger::LldbDap => {
            entry.insert("type".into(), json!("lldb-dap"));
            entry.insert("request".into(), json!("launch"));
            entry.insert("name".into(), json!(target.name()));
            entry.insert(
                "program".into(),
                json!(format!(
                    "${{workspaceFolder}}/target/debug/{}",
                    target.binary
                )),
            );
            entry.insert("preLaunchTask".into(), json!("rust: cargo build"));
            entry.insert("args".into(), json!(target.run.arguments));
            entry.insert("cwd".into(), json!(cwd));

            let env: Vec<String> = target
                .run
                .environment
                .iter()
                .map(|(name, text)| format!("{name}={text}"))
                .collect();

            entry.insert("env".into(), json!(env));
        }
    }

    entry.insert(MARKER.into(), json!(true));
    Value::Object(entry)
}

/// Adds the event breakpoints to a VS Code entry, as `preRunCommands`, which CodeLLDB and
/// `lldb-dap` both run in LLDB.  Without breakpoints the entry stays as it is.
///
/// # Arguments
///
/// * `entry` - The entry, from [`launch_entry`].
/// * `handlers` - The handlers to stop in.
fn add_breakpoints(entry: &mut Value, handlers: &[String]) {
    let commands = event_breakpoints::pre_run_commands(handlers);

    if let Some(entry) = entry.as_object_mut()
        && !commands.is_empty()
    {
        entry.insert("preRunCommands".into(), json!(commands));
    }
}

/// Removes the comments and trailing commas VS Code allows in its JSON files, so the text can be
/// read as JSON.  Text inside strings is kept as it is.
///
/// # Arguments
///
/// * `text` - Such as the contents of `launch.json`.
///
/// # Returns
///
/// Plain JSON text.
fn strip_jsonc(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    // Comments first: they may hide a trailing comma's closing bracket.
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                plain.push(c);

                while let Some(c) = chars.next() {
                    plain.push(c);

                    match c {
                        '\\' => plain.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        plain.push(c);
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();

                let mut last = ' ';

                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }

                    last = c;
                }

                plain.push(' ');
            }
            c => plain.push(c),
        }
    }

    let mut json = String::with_capacity(plain.len());
    let mut chars = plain.char_indices().peekable();

    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                json.push(c);

                while let Some((_, c)) = chars.next() {
                    json.push(c);

                    match c {
                        '\\' => json.extend(chars.next().map(|(_, c)| c)),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ',' if matches!(plain[at + 1..].trim_start().chars().next(), Some(']' | '}')) => {}
            c => json.push(c),
        }
    }

    json
}

/// Puts Chassis's entry into `launch.json`, leaving every entry written by hand as it is.
/// Chassis's earlier entries, those marked with [`MARKER`], make way for the new one, which
/// takes the first one's place; without any, it goes last.
///
/// # Arguments
///
/// * `existing` - The file's text; `None` when there is no file.
/// * `entry` - The entry, from [`launch_entry`].
///
/// # Returns
///
/// The new text; `None` when the file already says the same, so it needn't be written.
///
/// # Errors
///
/// A message when the file isn't JSON, even without comments and trailing commas, or its
/// `configurations` isn't a list: the file is left alone.
pub fn merge_launch_json(existing: Option<&str>, entry: Value) -> Result<Option<String>, String> {
    let old = match existing {
        Some(text) => Some(
            serde_json::from_str::<Value>(&strip_jsonc(text))
                .map_err(|error| format!("{LAUNCH_JSON} can't be read: {error}"))?,
        ),
        None => None,
    };
    let mut root = match &old {
        Some(Value::Object(root)) => root.clone(),
        Some(_) => return Err(format!("{LAUNCH_JSON} is not a JSON object")),
        None => {
            let mut root = Map::new();

            root.insert("version".into(), json!("0.2.0"));
            root
        }
    };
    let configurations = match root.get("configurations") {
        None => Vec::new(),
        Some(Value::Array(list)) => list.clone(),
        Some(_) => return Err(format!("{LAUNCH_JSON}'s configurations is not a list")),
    };
    let mut merged = Vec::with_capacity(configurations.len() + 1);
    let mut entry = Some(entry);

    for configuration in configurations {
        if configuration.get(MARKER) == Some(&Value::Bool(true)) {
            merged.extend(entry.take());
        } else {
            merged.push(configuration);
        }
    }

    merged.extend(entry);
    root.insert("configurations".into(), Value::Array(merged));

    let root = Value::Object(root);

    if old.as_ref() == Some(&root) {
        return Ok(None);
    }

    let text = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;

    Ok(Some(format!("{text}\n")))
}

/// Moves Chassis's entry to the start of `launch.json`'s configurations, which is the one VS Code
/// selects in a workspace where none was chosen yet.
///
/// # Arguments
///
/// * `project` - The project.
///
/// # Returns
///
/// `Ok` once the entry is first, or when the file has none.
///
/// # Errors
///
/// A message if the file can't be read or written.
pub(crate) fn put_first(project: &Project) -> Result<(), String> {
    if !project.has_file(LAUNCH_JSON) {
        return Ok(());
    }

    let text = project
        .read_string(LAUNCH_JSON)
        .map_err(|error| error.to_string())?;
    let mut root: Value = serde_json::from_str(&strip_jsonc(&text))
        .map_err(|error| format!("{LAUNCH_JSON} can't be read: {error}"))?;
    let Some(list) = root.get_mut("configurations").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    let Some(at) = list
        .iter()
        .position(|entry| entry.get(MARKER) == Some(&Value::Bool(true)))
    else {
        return Ok(());
    };

    if at == 0 {
        return Ok(());
    }

    let entry = list.remove(at);

    list.insert(0, entry);

    let text = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;

    project
        .write(Path::new(LAUNCH_JSON), format!("{text}\n").as_bytes())
        .map_err(|error| error.to_string())
}

/// Escapes text for an XML attribute.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The text with `&`, `<`, `>`, `"`, and line breaks escaped.
fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\n' => escaped.push_str("&#10;"),
            '\r' => escaped.push_str("&#13;"),
            '\t' => escaped.push_str("&#9;"),
            c => escaped.push(c),
        }
    }

    escaped
}

/// Returns where the target's run configuration goes: the file name JetBrains itself gives a
/// shared configuration, its name with every character other than letters, digits, `-`, `_`, and
/// `.` made `_`.
///
/// # Arguments
///
/// * `target` - The target.
///
/// # Returns
///
/// Such as `.idea/runConfigurations/Chassis__demo.xml`, relative to the project.
pub fn run_configuration_path(target: &Target) -> PathBuf {
    let file: String = target
        .name()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();

    Path::new(RUN_CONFIGURATIONS).join(format!("{file}.xml"))
}

/// Returns the shared run configuration of RustRover and the other IntelliJ IDEs for a target: a
/// configuration of the Cargo command type, which their run menu can run and debug.
///
/// # Arguments
///
/// * `target` - What it starts.
///
/// # Returns
///
/// The XML file's text.
pub fn run_configuration(target: &Target) -> String {
    let mut command = devtools::with_feature(
        vec![format!(
            "run --package {} --bin {}",
            target.package, target.binary
        )],
        target.devtools,
    )
    .join(" ");

    if !target.run.arguments.is_empty() {
        command.push_str(" -- ");
        command.push_str(&join_words(&target.run.arguments));
    }

    let directory = match &target.run.working_directory {
        Some(folder) => format!("file://$PROJECT_DIR$/{folder}"),
        None => "file://$PROJECT_DIR$".to_string(),
    };
    let envs = if target.run.environment.is_empty() {
        "    <envs />\n".to_string()
    } else {
        let lines: String = target
            .run
            .environment
            .iter()
            .map(|(name, text)| {
                format!(
                    "      <env name=\"{}\" value=\"{}\" />\n",
                    xml_escape(name),
                    xml_escape(text)
                )
            })
            .collect();

        format!("    <envs>\n{lines}    </envs>\n")
    };

    format!(
        "<component name=\"ProjectRunConfigurationManager\">\n  \
         <configuration default=\"false\" name=\"{name}\" type=\"CargoCommandRunConfiguration\" \
         factoryName=\"Cargo Command\">\n    \
         <option name=\"command\" value=\"{command}\" />\n    \
         <option name=\"workingDirectory\" value=\"{directory}\" />\n\
         {envs}    \
         <option name=\"emulateTerminal\" value=\"false\" />\n    \
         <option name=\"channel\" value=\"DEFAULT\" />\n    \
         <option name=\"requiredFeatures\" value=\"true\" />\n    \
         <option name=\"allFeatures\" value=\"false\" />\n    \
         <option name=\"withSudo\" value=\"false\" />\n    \
         <option name=\"backtrace\" value=\"SHORT\" />\n    \
         <method v=\"2\">\n      \
         <option name=\"CARGO.BUILD_TASK_PROVIDER\" enabled=\"true\" />\n    \
         </method>\n  \
         </configuration>\n\
         </component>\n",
        name = xml_escape(&target.name()),
        command = xml_escape(&command),
        directory = xml_escape(&directory),
    )
}

/// Returns whether a run configuration file is Chassis's to change: a Cargo command named
/// `Chassis: <binary>`.
///
/// # Arguments
///
/// * `text` - The file's text.
/// * `target` - The target.
///
/// # Returns
///
/// `true` when Chassis may write over it.
fn owns_run_configuration(text: &str, target: &Target) -> bool {
    text.contains(&format!("name=\"{}\"", xml_escape(&target.name())))
        && text.contains("type=\"CargoCommandRunConfiguration\"")
}

/// What happened to one IDE's configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Generation is turned off for the IDE, so nothing was looked at.
    Off,
    /// The file already said the same, so it wasn't written.
    Unchanged,
    /// The file was written.
    Written,
    /// The file was left alone, for the reason given: it can't be read, or a file written by hand
    /// is in the way.
    Kept(String),
}

/// What [`write()`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// VS Code's `launch.json`.
    pub vscode: Outcome,
    /// The IntelliJ IDEs' run configuration.
    pub intellij: Outcome,
    /// Git ignores `.idea/runConfigurations`, so the run configuration isn't shared; see
    /// [`share_with_git`].
    pub ignored: bool,
}

impl Report {
    /// Says what happened, for the status bar.
    ///
    /// # Returns
    ///
    /// Such as `Debug configurations updated for VS Code and RustRover`; `None` when nothing was
    /// written and nothing went wrong.
    pub fn describe(&self) -> Option<String> {
        let written: Vec<&str> = [(&self.vscode, "VS Code"), (&self.intellij, "RustRover")]
            .into_iter()
            .filter_map(|(outcome, name)| (*outcome == Outcome::Written).then_some(name))
            .collect();
        let mut parts = Vec::new();

        if !written.is_empty() {
            parts.push(format!(
                "Debug configurations updated for {}",
                written.join(" and ")
            ));
        }

        for outcome in [&self.vscode, &self.intellij] {
            if let Outcome::Kept(reason) = outcome {
                parts.push(reason.clone());
            }
        }

        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

/// Writes the project's debug configurations for the IDEs `settings` turns on, each only when
/// its contents change.  Nothing is written in a browser, which has no IDE.
///
/// # Arguments
///
/// * `project` - The project.
/// * `settings` - Which IDEs, and VS Code's debugger.
/// * `breakpoints` - The handlers VS Code's debugger stops in; see
///   [`event_breakpoints`].
///
/// # Returns
///
/// What happened.
///
/// # Errors
///
/// [`ProjectError`] if `Cargo.toml` can't be read, or a configuration can't be written.
pub fn write(
    project: &Project,
    settings: &DebugSettings,
    breakpoints: &[String],
) -> Result<Report, ProjectError> {
    let mut report = Report {
        vscode: Outcome::Off,
        intellij: Outcome::Off,
        ignored: false,
    };

    if web::BROWSER {
        return Ok(report);
    }

    let target = Target::of(project)?;

    if settings.vscode {
        let existing = if project.has_file(LAUNCH_JSON) {
            Some(project.read_string(LAUNCH_JSON)?)
        } else {
            None
        };

        let mut entry = launch_entry(&target, settings.debugger);

        add_breakpoints(&mut entry, breakpoints);
        report.vscode = match merge_launch_json(existing.as_deref(), entry) {
            Err(reason) => Outcome::Kept(reason),
            Ok(None) => Outcome::Unchanged,
            Ok(Some(text)) => {
                project.write(Path::new(LAUNCH_JSON), text.as_bytes())?;
                Outcome::Written
            }
        };
    }

    if settings.intellij {
        let rel = run_configuration_path(&target);
        let text = run_configuration(&target);
        let existing = if project.has_file(&rel) {
            Some(project.read_string(&rel)?)
        } else {
            None
        };

        report.intellij = match existing {
            Some(old) if old == text => Outcome::Unchanged,
            Some(old) if !owns_run_configuration(&old, &target) => Outcome::Kept(format!(
                "{} was written by hand, so it was left alone",
                rel.display()
            )),
            _ => {
                project.write(&rel, text.as_bytes())?;
                Outcome::Written
            }
        };
        report.ignored = vcs::is_ignored(project.root(), &rel);
    }

    Ok(report)
}

/// Changes `.gitignore` text so Git shares `.idea/runConfigurations`: a line that ignores the
/// whole `.idea` folder ignores only what is in it instead (Git can't share a file inside an
/// ignored folder), and a last line shares the run configurations.
///
/// # Arguments
///
/// * `text` - The project's `.gitignore`; empty when it has none.
///
/// # Returns
///
/// The new text; the same when it already shares them.
pub fn unignore(text: &str) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| match line.trim() {
            "/.idea" | "/.idea/" => "/.idea/*".to_string(),
            ".idea" | ".idea/" => "**/.idea/*".to_string(),
            _ => line.to_string(),
        })
        .collect();

    if !lines.iter().any(|line| line.trim() == SHARE_LINE) {
        lines.push(SHARE_LINE.to_string());
    }

    let mut joined = lines.join("\n");

    joined.push('\n');
    joined
}

/// Makes Git share the project's run configurations, by changing its `.gitignore` (see
/// [`unignore`]), which is made when it is missing.
///
/// # Arguments
///
/// * `project` - The project.
///
/// # Returns
///
/// `true` when Git now shares them; `false` when another `.gitignore`, such as one above the
/// project, still ignores them.
///
/// # Errors
///
/// [`ProjectError`] if `.gitignore` or `Cargo.toml` can't be read, or `.gitignore` can't be
/// written.
pub fn share_with_git(project: &Project) -> Result<bool, ProjectError> {
    let old = if project.has_file(GITIGNORE) {
        project.read_string(GITIGNORE)?
    } else {
        String::new()
    };
    let new = unignore(&old);

    if new != old {
        project.write(Path::new(GITIGNORE), new.as_bytes())?;
    }

    let rel = run_configuration_path(&Target::of(project)?);

    Ok(!vcs::is_ignored(project.root(), &rel))
}
