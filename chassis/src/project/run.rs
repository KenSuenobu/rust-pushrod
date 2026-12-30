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

//! # Run settings
//!
//! How the project's application is started: its arguments, its environment, and its working
//! directory.  They are saved in `[package.metadata.chassis.run]` of the project's `Cargo.toml`,
//! chosen in **Run ▸ Debug Settings…** ([`debug_settings`](crate::debug_settings)), and used by
//! **Run** and by the debug configurations Chassis writes for the developer's IDE
//! ([`debug`](crate::debug)).
//!
//! ```toml
//! [package.metadata.chassis.run]
//! args = ["--verbose", "My File.txt"]
//! env = { RUST_LOG = "debug" }
//! working_directory = "assets"
//! ```
//!
//! | Setting | Values | Without it |
//! |---|---|---|
//! | `args` | the arguments, a list of text | none |
//! | `env` | the environment variables added to the application's, a table of text | none |
//! | `working_directory` | the folder the application starts in, relative to the project | the project's folder |
//!
//! ```mermaid
//! flowchart LR
//!     dialog[Debug Settings] --> manifest["Cargo.toml: [package.metadata.chassis.run]"]
//!     manifest --> run[Run]
//!     manifest --> ide[.vscode/launch.json and .idea/runConfigurations]
//! ```

use std::path::Path;

use toml_edit::{Array, InlineTable, TableLike, value};

use super::settings::edit_chassis_table;
use super::{Project, ProjectError};

/// The table of the run settings in `[package.metadata.chassis]`.
const RUN_KEY: &str = "run";

/// The key of the arguments in the run settings.
const ARGS_KEY: &str = "args";

/// The key of the environment in the run settings.
const ENV_KEY: &str = "env";

/// The key of the working directory in the run settings.
const DIRECTORY_KEY: &str = "working_directory";

/// How the project's application is started: `[package.metadata.chassis.run]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunSettings {
    /// The arguments the application is given, in order.
    pub arguments: Vec<String>,
    /// The environment variables added to the application's, as names and values, in order.
    pub environment: Vec<(String, String)>,
    /// The folder the application starts in, relative to the project; `None` for the project's
    /// folder.
    pub working_directory: Option<String>,
}

impl RunSettings {
    /// Checks that the settings can be saved and used.
    ///
    /// # Returns
    ///
    /// What is wrong, in one line; `None` when nothing is.
    pub fn problem(&self) -> Option<String> {
        if let Some((name, _)) = self
            .environment
            .iter()
            .find(|(name, _)| name.is_empty() || name.contains(['=', '\0']))
        {
            return Some(format!(
                "\"{name}\" is not the name of an environment variable"
            ));
        }

        let directory = self.working_directory.as_deref()?;
        let path = Path::new(directory);

        if path.is_absolute()
            || directory.starts_with(['/', '\\'])
            || path
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Some("The working directory must be a folder inside the project".to_string());
        }

        None
    }
}

/// Reads the run settings.
///
/// # Arguments
///
/// * `chassis` - The manifest's `[package.metadata.chassis]`, if it has one.
///
/// # Returns
///
/// The settings; the defaults without `[package.metadata.chassis.run]`.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if a setting has the wrong type.
pub(crate) fn read_run(chassis: Option<&dyn TableLike>) -> Result<RunSettings, ProjectError> {
    let wrong = |key: &str, expected: &str| ProjectError::Manifest {
        message: format!("[package.metadata.chassis.run] {key} must be {expected}"),
    };
    let Some(item) = chassis.and_then(|table| table.get(RUN_KEY)) else {
        return Ok(RunSettings::default());
    };
    let table = item.as_table_like().ok_or_else(|| ProjectError::Manifest {
        message: format!("[package.metadata.chassis] {RUN_KEY} must be a table"),
    })?;
    let arguments = match table.get(ARGS_KEY) {
        None => Vec::new(),
        Some(item) => item
            .as_array()
            .and_then(|list| {
                list.iter()
                    .map(|argument| argument.as_str().map(str::to_string))
                    .collect::<Option<_>>()
            })
            .ok_or_else(|| wrong(ARGS_KEY, "a list of text"))?,
    };
    let environment = match table.get(ENV_KEY) {
        None => Vec::new(),
        Some(item) => item
            .as_table_like()
            .and_then(|variables| {
                variables
                    .iter()
                    .map(|(name, value)| Some((name.to_string(), value.as_str()?.to_string())))
                    .collect::<Option<_>>()
            })
            .ok_or_else(|| wrong(ENV_KEY, "a table of text"))?,
    };
    let working_directory = table
        .get(DIRECTORY_KEY)
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| wrong(DIRECTORY_KEY, "text"))
        })
        .transpose()?
        .filter(|directory| !directory.is_empty());

    Ok(RunSettings {
        arguments,
        environment,
        working_directory,
    })
}

/// Sets the run settings in manifest text.  An empty setting is removed, and so is the table when
/// all of them are.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `run` - The settings.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the text is not TOML, or `package`, `metadata`, `chassis`, or
/// `run` is not a table.
fn write_run(text: &str, run: &RunSettings) -> Result<String, ProjectError> {
    edit_chassis_table(text, RUN_KEY, &mut |table| {
        if run.arguments.is_empty() {
            table.remove(ARGS_KEY);
        } else {
            let arguments: Array = run.arguments.iter().map(String::as_str).collect();

            table.insert(ARGS_KEY, value(arguments));
        }

        if run.environment.is_empty() {
            table.remove(ENV_KEY);
        } else {
            let mut variables = InlineTable::new();

            for (name, text) in &run.environment {
                variables.insert(name, text.as_str().into());
            }

            table.insert(ENV_KEY, value(variables));
        }

        match &run.working_directory {
            Some(directory) if !directory.is_empty() => {
                table.insert(DIRECTORY_KEY, value(directory.as_str()));
            }
            _ => {
                table.remove(DIRECTORY_KEY);
            }
        }
    })
}

/// Splits a line typed by a person into words, as a shell would without expanding anything:
/// spaces separate words, and double or single quotes keep spaces inside one.  Inside double
/// quotes, and outside quotes, a backslash keeps the next character as it is.
///
/// # Arguments
///
/// * `line` - Such as `--name "My File.txt" -v`.
///
/// # Returns
///
/// The words, such as `["--name", "My File.txt", "-v"]`.
///
/// # Errors
///
/// A message when a quote is not closed.
pub fn split_words(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars();

    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;

                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err("A ' quote is not closed".to_string()),
                    }
                }
            }
            '"' => {
                in_word = true;

                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => word.extend(chars.next()),
                        Some(c) => word.push(c),
                        None => return Err("A \" quote is not closed".to_string()),
                    }
                }
            }
            '\\' => {
                in_word = true;
                word.extend(chars.next());
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }

    if in_word {
        words.push(word);
    }

    Ok(words)
}

/// Joins words into a line that [`split_words`] splits into the same words: a word with a space,
/// a quote, or a backslash in it, or an empty one, is put in double quotes.
///
/// # Arguments
///
/// * `words` - The words.
///
/// # Returns
///
/// The line, such as `--name "My File.txt" -v`.
pub fn join_words<S: AsRef<str>>(words: &[S]) -> String {
    words
        .iter()
        .map(|word| {
            let word = word.as_ref();

            if !word.is_empty()
                && !word.contains(|c: char| c.is_whitespace() || "\"'\\".contains(c))
            {
                return word.to_string();
            }

            let mut quoted = String::from("\"");

            for c in word.chars() {
                if c == '"' || c == '\\' {
                    quoted.push('\\');
                }

                quoted.push(c);
            }

            quoted.push('"');
            quoted
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Project {
    /// Chooses how the project's application is started: saves its arguments, environment, and
    /// working directory in `Cargo.toml` (see [`run`](super::run)) and keeps the rest of the file
    /// as it was.  The next **Run** uses them; the IDE's debug configurations follow when
    /// [`debug::ide_config::write`](crate::debug::ide_config::write) runs.
    ///
    /// # Arguments
    ///
    /// * `run` - The settings.
    ///
    /// # Returns
    ///
    /// `Ok(())` once `Cargo.toml` is written.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if the settings have a [problem](RunSettings::problem), or
    /// `Cargo.toml` is not TOML or can't hold them; and [`ProjectError::Io`] if the file cannot be
    /// read or written.
    pub fn set_run_settings(&mut self, run: RunSettings) -> Result<(), ProjectError> {
        if let Some(message) = run.problem() {
            return Err(ProjectError::Manifest { message });
        }

        let rel = Path::new("Cargo.toml");
        let text = write_run(&self.read_string(rel)?, &run)?;

        self.write(rel, text.as_bytes())?;
        self.package.run = run;
        Ok(())
    }
}
