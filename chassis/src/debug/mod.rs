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

//! # Debugging in the developer's own IDE
//!
//! Chassis has no debugger of its own: VS Code and RustRover already debug Rust well.  Instead
//! it writes, and keeps current, the debug configurations those IDEs read
//! ([`ide_config`]), so debugging the project is one click there:
//!
//! * **VS Code:** an entry named `Chassis: <binary>` in `.vscode/launch.json`, for CodeLLDB or
//!   for `lldb-dap`.
//! * **RustRover and other IntelliJ IDEs:** a shared run configuration of the Cargo command
//!   type in `.idea/runConfigurations/`.
//!
//! What goes in them comes from the project: the binary of its Cargo target, and its
//! [run settings](crate::project::run).  The choices of how, kept with the workspace settings
//! ([`settings`](crate::settings)) and chosen in **Run ▸ Debug Settings…**
//! ([`debug_settings`](crate::debug_settings)), are the [`DebugSettings`]: the preferred IDE,
//! which IDEs get configurations, and VS Code's debugger.  [`detect`] says which IDEs and
//! debuggers are installed, so the dialog can show them and suggest CodeLLDB when VS Code has
//! no Rust debugger.  [`open_in_ide`] takes the developer from a place in Chassis to the same
//! place in the IDE, and opens the project there to debug it.  [`event_breakpoints`] stops the
//! debugger in the handler of a chosen widget's event.
//!
//! ```mermaid
//! flowchart LR
//!     open[A project opens] --> write[ide_config::write]
//!     dialog[Debug Settings, OK] --> write
//!     write --> vscode[.vscode/launch.json]
//!     write --> idea[.idea/runConfigurations/Chassis__binary.xml]
//!     vscode --> code[VS Code: Run and Debug]
//!     idea --> rustrover[RustRover: run menu]
//! ```

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub mod event_breakpoints;
pub mod ide_config;
pub mod open_in_ide;

/// The IDE the developer prefers, a workspace setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ide {
    /// Visual Studio Code.
    #[default]
    VsCode,
    /// JetBrains RustRover.
    RustRover,
    /// Another IntelliJ IDE with Rust support, such as IntelliJ IDEA or CLion.
    IntelliJ,
    /// None: the developer debugs some other way.
    None,
}

impl Ide {
    /// Every choice, in the order the dialog lists them.
    pub const ALL: [Ide; 4] = [Ide::VsCode, Ide::RustRover, Ide::IntelliJ, Ide::None];

    /// Returns the name the settings file uses for the choice.
    ///
    /// # Returns
    ///
    /// `vscode`, `rustrover`, `intellij`, or `none`.
    pub fn key(self) -> &'static str {
        match self {
            Ide::VsCode => "vscode",
            Ide::RustRover => "rustrover",
            Ide::IntelliJ => "intellij",
            Ide::None => "none",
        }
    }

    /// Returns the choice's name for people.
    ///
    /// # Returns
    ///
    /// Such as `VS Code` or `Another IntelliJ IDE`.
    pub fn label(self) -> &'static str {
        match self {
            Ide::VsCode => "VS Code",
            Ide::RustRover => "RustRover",
            Ide::IntelliJ => "Another IntelliJ IDE",
            Ide::None => "None",
        }
    }
}

/// The debugger VS Code's configuration uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Debugger {
    /// The CodeLLDB extension (`vadimcn.vscode-lldb`), which builds with Cargo itself.
    #[default]
    CodeLldb,
    /// LLVM's `lldb-dap` extension (`llvm-vs-code-extensions.lldb-dap`), which runs a program
    /// that rust-analyzer's `cargo build` task built.
    LldbDap,
}

impl Debugger {
    /// Returns the name the settings file uses for the choice.
    ///
    /// # Returns
    ///
    /// `codelldb` or `lldb-dap`.
    pub fn key(self) -> &'static str {
        match self {
            Debugger::CodeLldb => "codelldb",
            Debugger::LldbDap => "lldb-dap",
        }
    }
}

/// How Chassis sets up the developer's IDE for debugging: a part of the workspace settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebugSettings {
    /// The IDE the developer prefers.
    pub preferred: Ide,
    /// Whether Chassis writes VS Code's `.vscode/launch.json`.
    pub vscode: bool,
    /// Whether Chassis writes the run configuration of RustRover and the other IntelliJ IDEs, in
    /// `.idea/runConfigurations/`.
    pub intellij: bool,
    /// The debugger of VS Code's configuration.
    pub debugger: Debugger,
}

impl Default for DebugSettings {
    /// Returns the settings of a new workspace.
    ///
    /// # Returns
    ///
    /// VS Code preferred, with CodeLLDB, and configurations for both kinds of IDE.
    fn default() -> Self {
        Self {
            preferred: Ide::VsCode,
            vscode: true,
            intellij: true,
            debugger: Debugger::CodeLldb,
        }
    }
}

impl DebugSettings {
    /// Reads the settings from the workspace settings file's `debugging` object.
    ///
    /// # Arguments
    ///
    /// * `value` - The object; `None` when the file has none.
    ///
    /// # Returns
    ///
    /// The settings; a missing or unknown value is left at its default.
    pub fn from_json(value: Option<&Value>) -> Self {
        let defaults = Self::default();
        let Some(value) = value else {
            return defaults;
        };
        let text = |key: &str| value.get(key).and_then(Value::as_str);
        let flag =
            |key: &str, default: bool| value.get(key).and_then(Value::as_bool).unwrap_or(default);

        Self {
            preferred: Ide::ALL
                .into_iter()
                .find(|ide| Some(ide.key()) == text("preferred_ide"))
                .unwrap_or(defaults.preferred),
            vscode: flag("vscode", defaults.vscode),
            intellij: flag("intellij", defaults.intellij),
            debugger: [Debugger::CodeLldb, Debugger::LldbDap]
                .into_iter()
                .find(|debugger| Some(debugger.key()) == text("vscode_debugger"))
                .unwrap_or(defaults.debugger),
        }
    }

    /// Writes the settings as the workspace settings file's `debugging` object.
    ///
    /// # Returns
    ///
    /// The object.
    pub fn to_json(&self) -> Value {
        json!({
            "preferred_ide": self.preferred.key(),
            "vscode": self.vscode,
            "intellij": self.intellij,
            "vscode_debugger": self.debugger.key(),
        })
    }
}

/// The IDEs and VS Code debuggers installed on this computer, as far as [`detect`] can tell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Installed {
    /// VS Code: its `code` command is on `PATH`, or it is in `Applications` on macOS.
    pub vscode: bool,
    /// RustRover.
    pub rustrover: bool,
    /// IntelliJ IDEA or CLion.
    pub intellij: bool,
    /// VS Code's CodeLLDB extension.
    pub codelldb: bool,
    /// VS Code's `lldb-dap` extension.
    pub lldb_dap: bool,
}

impl Installed {
    /// Says which IDEs were found, for the Debug Settings dialog.
    ///
    /// # Returns
    ///
    /// Such as `Detected: VS Code, RustRover`, or `No IDE detected`.
    pub fn describe(&self) -> String {
        let found: Vec<&str> = [
            (self.vscode, "VS Code"),
            (self.rustrover, "RustRover"),
            (self.intellij, "IntelliJ IDEA or CLion"),
        ]
        .into_iter()
        .filter_map(|(found, name)| found.then_some(name))
        .collect();

        if found.is_empty() {
            "No IDE detected".to_string()
        } else {
            format!("Detected: {}", found.join(", "))
        }
    }

    /// Suggests installing CodeLLDB when VS Code is installed and has no Rust debugger.
    ///
    /// # Returns
    ///
    /// The suggestion; `None` when VS Code is missing or has CodeLLDB or `lldb-dap`.
    pub fn suggestion(&self) -> Option<&'static str> {
        (self.vscode && !self.codelldb && !self.lldb_dap).then_some(
            "VS Code has no Rust debugger: install the CodeLLDB extension (vadimcn.vscode-lldb).",
        )
    }
}

/// The commands that start each IDE, as they are found on `PATH`.
const VSCODE_COMMANDS: [&str; 3] = ["code", "code.cmd", "code-insiders"];

/// RustRover's commands.
const RUSTROVER_COMMANDS: [&str; 4] = [
    "rustrover",
    "rustrover.sh",
    "rustrover.cmd",
    "rustrover64.exe",
];

/// The commands of the other IntelliJ IDEs with Rust support.
const INTELLIJ_COMMANDS: [&str; 8] = [
    "idea",
    "idea.sh",
    "idea.cmd",
    "idea64.exe",
    "clion",
    "clion.sh",
    "clion.cmd",
    "clion64.exe",
];

/// Says which IDEs and VS Code debuggers are installed, from `PATH`, the user's home folder,
/// and on macOS the `Applications` folders.
///
/// # Returns
///
/// What was found.
pub fn detect() -> Installed {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    detect_in(std::env::var_os("PATH").as_deref(), home.as_deref())
}

/// Says which IDEs and VS Code debuggers are installed, given where to look: [`detect`] without
/// the environment.
///
/// # Arguments
///
/// * `path` - The folders of commands, as the `PATH` variable lists them.
/// * `home` - The user's home folder, where VS Code keeps its extensions in `.vscode/extensions`
///   and macOS has `Applications`.
///
/// # Returns
///
/// What was found.
pub fn detect_in(path: Option<&OsStr>, home: Option<&Path>) -> Installed {
    let folders: Vec<PathBuf> = path
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .collect();
    let on_path = |commands: &[&str]| {
        folders.iter().any(|folder| {
            commands
                .iter()
                // storage-check: allow (looks for the IDE's command on PATH, outside any project)
                .any(|command| folder.join(command).is_file())
        })
    };
    let mut applications = vec![PathBuf::from("/Applications")];

    applications.extend(home.map(|home| home.join("Applications")));

    let app = |prefix: &str| {
        cfg!(target_os = "macos")
            && applications
                .iter()
                .any(|folder| names_in(folder).iter().any(|name| name.starts_with(prefix)))
    };
    let extensions = home
        .map(|home| names_in(&home.join(".vscode").join("extensions")))
        .unwrap_or_default();
    let extension = |prefix: &str| extensions.iter().any(|name| name.starts_with(prefix));

    Installed {
        vscode: on_path(&VSCODE_COMMANDS) || app("Visual Studio Code"),
        rustrover: on_path(&RUSTROVER_COMMANDS) || app("RustRover"),
        intellij: on_path(&INTELLIJ_COMMANDS) || app("IntelliJ IDEA") || app("CLion"),
        codelldb: extension("vadimcn.vscode-lldb-"),
        lldb_dap: extension("llvm-vs-code-extensions.lldb-dap-"),
    }
}

/// Returns the names of the entries of a folder outside any project.
///
/// # Arguments
///
/// * `folder` - The folder.
///
/// # Returns
///
/// The names; none when the folder can't be read.
fn names_in(folder: &Path) -> Vec<String> {
    // storage-check: allow (lists the user's VS Code extensions and applications, not a project)
    let Ok(entries) = folder.read_dir() else {
        return Vec::new();
    };

    entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}
