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

//! # Project settings
//!
//! The choices a project makes about its platform, saved in `[package.metadata.chassis]` of its
//! `Cargo.toml`, and chosen in **Project ▸ Project Settings…**
//! ([`project_settings`](crate::project_settings)).
//!
//! ```toml
//! [package.metadata.chassis]
//! resources = "demo.prsc"
//! file_chooser = "native"
//! ```
//!
//! | Setting | Values | Without it |
//! |---|---|---|
//! | `file_chooser` | `"pushrod"`, Pushrod's chooser everywhere; `"native"`, the system's Open and Save dialogs on Windows and macOS, and Pushrod's chooser elsewhere | `"pushrod"` |
//! | `flatpak.filesystem` | which of the user's files a Flatpak of the application sees: `"home"`, `"host"`, `"none"`, or a list of folders such as `["xdg-documents"]` ([`FilesystemAccess`]) | `"home"` |
//! | `flatpak.reason` | why it needs that access, in one line | a standard reason for `"home"` and `"none"`; the others need one |
//! | `flatpak.app_id`, `flatpak.name`, `flatpak.icon`, `flatpak.network` | edited by hand; see [`FlatpakSettings`] | worked out from the project ([`flatpak`](crate::package::flatpak)) |
//!
//! The generated wiring ([`wiring`](crate::codegen::wiring)) makes the choice when the
//! application starts, so no code the developer wrote changes.  The designer's own choosers are
//! always Pushrod's.
//!
//! ```mermaid
//! flowchart LR
//!     dialog[Project Settings] --> manifest["Cargo.toml: file_chooser"]
//!     manifest --> wiring[src/generated/*_wiring.rs]
//!     wiring --> app[set_file_chooser_style when the application starts]
//! ```

use std::path::Path;

use pushrod::file_dialog::FileChooserStyle;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, value};

use super::{Package, Project, ProjectError};

/// The key of the file chooser setting in `[package.metadata.chassis]`.
const FILE_CHOOSER_KEY: &str = "file_chooser";

/// The value that chooses Pushrod's chooser.
const PUSHROD_VALUE: &str = "pushrod";

/// The value that chooses the system's dialogs where there are any.
const NATIVE_VALUE: &str = "native";

/// The table of the Flatpak settings in `[package.metadata.chassis]`.
const FLATPAK_KEY: &str = "flatpak";

/// The key of the filesystem access in the Flatpak settings.
const FILESYSTEM_KEY: &str = "filesystem";

/// The key of the reason for the filesystem access in the Flatpak settings.
const REASON_KEY: &str = "reason";

/// The user's folders a Flatpak can be given one by one, by Flatpak's names for them.
pub const FOLDERS: [&str; 8] = [
    "xdg-desktop",
    "xdg-documents",
    "xdg-download",
    "xdg-music",
    "xdg-pictures",
    "xdg-public-share",
    "xdg-templates",
    "xdg-videos",
];

/// Which of the user's files a Flatpak of the application sees.  Pushrod's file chooser runs
/// inside the application, so it shows only these.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FilesystemAccess {
    /// The user's home folder: applications that open documents.
    #[default]
    Home,
    /// The whole system: file managers, terminals, and developer tools.
    Host,
    /// Some of the user's folders, by Flatpak's names ([`FOLDERS`]), such as `xdg-documents` or
    /// `xdg-pictures/Scans:ro`.
    Folders(Vec<String>),
    /// None of them: applications that never open the user's files.
    None,
}

impl FilesystemAccess {
    /// Returns what the access lets the application see, for people.
    ///
    /// # Returns
    ///
    /// Such as `the home folder` or `xdg-documents, xdg-pictures`.
    pub fn describe(&self) -> String {
        match self {
            FilesystemAccess::Home => "the home folder".to_string(),
            FilesystemAccess::Host => "the whole system".to_string(),
            FilesystemAccess::Folders(folders) => folders.join(", "),
            FilesystemAccess::None => "none of your files".to_string(),
        }
    }

    /// Returns the reason used when the project gives none.  The broad and the unusual choices
    /// have no such reason: only the developer knows it.
    ///
    /// # Returns
    ///
    /// The reason; empty for [`FilesystemAccess::Host`] and [`FilesystemAccess::Folders`].
    pub fn default_reason(&self) -> &'static str {
        match self {
            FilesystemAccess::Home => "The file chooser opens and saves files in the home folder",
            FilesystemAccess::None => "The application never opens the user's files",
            FilesystemAccess::Host | FilesystemAccess::Folders(_) => "",
        }
    }
}

/// How the project is packaged as a Flatpak: `[package.metadata.chassis.flatpak]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlatpakSettings {
    /// The application's ID, such as `com.example.TipCalculator`; `None` to make one from the
    /// project.
    pub app_id: Option<String>,
    /// The name people see; `None` to make one from the package's name.
    pub name: Option<String>,
    /// The icon, a square PNG or an SVG, relative to the project; `None` for a plain one.
    pub icon: Option<String>,
    /// Whether the application uses the network; `None` to look at the project's code.
    pub network: Option<bool>,
    /// Which of the user's files it sees.
    pub filesystem: FilesystemAccess,
    /// Why it needs that access, in one line; empty when the project does not say.
    pub reason: String,
}

impl FlatpakSettings {
    /// Returns why the application needs its filesystem access.
    ///
    /// # Returns
    ///
    /// The project's reason, on one line, or else the choice's
    /// [default](FilesystemAccess::default_reason); empty when there is neither.
    pub fn justification(&self) -> String {
        let reason = self.reason.split_whitespace().collect::<Vec<_>>().join(" ");

        if reason.is_empty() {
            self.filesystem.default_reason().to_string()
        } else {
            reason
        }
    }

    /// Checks the filesystem access and its reason.
    ///
    /// # Returns
    ///
    /// What is wrong, in one line; `None` when the project can be packaged with them.
    pub fn problem(&self) -> Option<String> {
        if let FilesystemAccess::Folders(folders) = &self.filesystem {
            if folders.is_empty() {
                return Some("Name the folders, such as xdg-documents".to_string());
            }

            if let Some(folder) = folders.iter().find(|folder| !is_folder(folder)) {
                return Some(format!("{folder} is not a folder such as xdg-documents"));
            }
        }

        let reason = self.justification();

        if reason.is_empty() {
            Some("Say why the application needs this access".to_string())
        } else if reason.contains("://") {
            // AppStream refuses a web address in a description.
            Some("The reason can't hold a web address".to_string())
        } else {
            None
        }
    }
}

/// Returns whether a text names one of the user's folders the way Flatpak does.
///
/// # Arguments
///
/// * `text` - Such as `xdg-documents`, `xdg-pictures/Scans`, or `xdg-music:ro`.
///
/// # Returns
///
/// `true` for one of [`FOLDERS`], with or without a folder in it and `:ro` or `:create`.
fn is_folder(text: &str) -> bool {
    let path = text
        .strip_suffix(":ro")
        .or_else(|| text.strip_suffix(":create"))
        .unwrap_or(text);
    let mut parts = path.split('/');

    parts.next().is_some_and(|first| FOLDERS.contains(&first))
        && parts.all(|part| {
            !matches!(part, "" | "." | "..") && !part.contains([':', ';', '\\', '"', '\n', '\r'])
        })
}

/// Reads the Flatpak settings.
///
/// # Arguments
///
/// * `chassis` - The manifest's `[package.metadata.chassis]`, if it has one.
///
/// # Returns
///
/// The settings; the defaults without `[package.metadata.chassis.flatpak]`.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if a setting has the wrong type, or `filesystem` is not one of its
/// values.  A missing reason is not an error here, so the project still opens; see
/// [`FlatpakSettings::problem`].
pub(crate) fn read_flatpak(
    chassis: Option<&dyn TableLike>,
) -> Result<FlatpakSettings, ProjectError> {
    let wrong = |key: &str, expected: &str| ProjectError::Manifest {
        message: format!("[package.metadata.chassis.flatpak] {key} must be {expected}"),
    };
    let Some(item) = chassis.and_then(|table| table.get(FLATPAK_KEY)) else {
        return Ok(FlatpakSettings::default());
    };
    let table = item.as_table_like().ok_or_else(|| ProjectError::Manifest {
        message: format!("[package.metadata.chassis] {FLATPAK_KEY} must be a table"),
    })?;
    let text = |key: &str| {
        table
            .get(key)
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| wrong(key, "text"))
            })
            .transpose()
    };
    let expected = "\"home\", \"host\", \"none\", or a list of folders";
    let filesystem = match table.get(FILESYSTEM_KEY) {
        None => FilesystemAccess::Home,
        Some(item) => match (item.as_str(), item.as_array()) {
            (Some("home"), _) => FilesystemAccess::Home,
            (Some("host"), _) => FilesystemAccess::Host,
            (Some("none"), _) => FilesystemAccess::None,
            (_, Some(list)) => FilesystemAccess::Folders(
                list.iter()
                    .map(|folder| folder.as_str().map(str::to_string))
                    .collect::<Option<_>>()
                    .ok_or_else(|| wrong(FILESYSTEM_KEY, expected))?,
            ),
            _ => return Err(wrong(FILESYSTEM_KEY, expected)),
        },
    };

    Ok(FlatpakSettings {
        app_id: text("app_id")?,
        name: text("name")?,
        icon: text("icon")?,
        network: table
            .get("network")
            .map(|item| {
                item.as_bool()
                    .ok_or_else(|| wrong("network", "true or false"))
            })
            .transpose()?,
        filesystem,
        reason: text(REASON_KEY)?.unwrap_or_default(),
    })
}

/// Reads the file chooser setting.
///
/// # Arguments
///
/// * `chassis` - The manifest's `[package.metadata.chassis]`, if it has one.
///
/// # Returns
///
/// The style; [`FileChooserStyle::Pushrod`] without the setting.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the setting is neither `"pushrod"` nor `"native"`.
pub(crate) fn read_file_chooser(
    chassis: Option<&dyn TableLike>,
) -> Result<FileChooserStyle, ProjectError> {
    let Some(item) = chassis.and_then(|table| table.get(FILE_CHOOSER_KEY)) else {
        return Ok(FileChooserStyle::Pushrod);
    };

    match item.as_str() {
        Some(PUSHROD_VALUE) => Ok(FileChooserStyle::Pushrod),
        Some(NATIVE_VALUE) => Ok(FileChooserStyle::NativeWhereAvailable),
        _ => Err(ProjectError::Manifest {
            message: format!(
                "[package.metadata.chassis] file_chooser must be \"{PUSHROD_VALUE}\" or \
                 \"{NATIVE_VALUE}\""
            ),
        }),
    }
}

/// Returns a table inside another, adding an empty one if it is missing.
///
/// # Arguments
///
/// * `parent` - The table that holds it.
/// * `key` - Its name.
/// * `inline` - Whether `parent` is an inline table, which can only hold inline tables.
///
/// # Returns
///
/// The table, and whether it is an inline table.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if `key` holds something that is not a table.
fn child_table<'a>(
    parent: &'a mut dyn TableLike,
    key: &str,
    inline: bool,
) -> Result<(&'a mut dyn TableLike, bool), ProjectError> {
    let item = parent.entry(key).or_insert_with(|| {
        if inline {
            value(InlineTable::new())
        } else {
            let mut table = Table::new();

            // No header of its own unless it gets a value.
            table.set_implicit(true);
            Item::Table(table)
        }
    });
    let inline = item.is_inline_table();
    let table = item
        .as_table_like_mut()
        .ok_or_else(|| ProjectError::Manifest {
            message: format!("`{key}` is not a table"),
        })?;

    Ok((table, inline))
}

/// Changes `[package.metadata.chassis]` in manifest text.  Nothing else changes, comments and
/// layout included.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `edit` - Changes the table, given whether it is an inline table.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// [`ProjectError::Manifest`] if the text is not TOML, or `package`, `metadata`, or `chassis`
/// is not a table; and the errors of `edit`.
fn edit_chassis(
    text: &str,
    edit: impl FnOnce(&mut dyn TableLike, bool) -> Result<(), ProjectError>,
) -> Result<String, ProjectError> {
    let mut doc: DocumentMut =
        text.parse()
            .map_err(|e: toml_edit::TomlError| ProjectError::Manifest {
                message: e.to_string(),
            })?;
    let (package, inline) = child_table(doc.as_table_mut(), "package", false)?;
    let (metadata, inline) = child_table(package, "metadata", inline)?;
    let (chassis, inline) = child_table(metadata, "chassis", inline)?;

    edit(chassis, inline)?;
    Ok(doc.to_string())
}

/// Changes a table inside `[package.metadata.chassis]` in manifest text, such as `run`, adding
/// it when it is missing and removing it when the change leaves it empty.  Nothing else changes,
/// comments and layout included.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `key` - The table's name in `[package.metadata.chassis]`.
/// * `edit` - Changes the table.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// The errors of [`edit_chassis`], and [`ProjectError::Manifest`] if `key` is not a table.
pub(super) fn edit_chassis_table(
    text: &str,
    key: &str,
    edit: &mut dyn FnMut(&mut dyn TableLike),
) -> Result<String, ProjectError> {
    edit_chassis(text, |chassis, inline| {
        let (table, _) = child_table(chassis, key, inline)?;

        edit(table);

        if table.is_empty() {
            chassis.remove(key);
        }

        Ok(())
    })
}

/// Sets the file chooser setting in manifest text.  Pushrod's chooser, the default, removes the
/// setting.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `style` - The style to choose.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// The errors of [`edit_chassis`].
fn write_file_chooser(text: &str, style: FileChooserStyle) -> Result<String, ProjectError> {
    edit_chassis(text, |chassis, _| {
        if style == FileChooserStyle::NativeWhereAvailable {
            chassis.insert(FILE_CHOOSER_KEY, value(NATIVE_VALUE));
        } else {
            chassis.remove(FILE_CHOOSER_KEY);
        }

        Ok(())
    })
}

/// Sets the filesystem access and its reason in manifest text.  The home folder with its standard
/// reason, the default, removes both.
///
/// # Arguments
///
/// * `text` - The contents of the project's `Cargo.toml`.
/// * `access` - The access to choose.
/// * `reason` - Why, on one line; empty for the choice's own reason.
///
/// # Returns
///
/// The new contents.
///
/// # Errors
///
/// The errors of [`edit_chassis`], and [`ProjectError::Manifest`] if `flatpak` is not a table.
fn write_filesystem(
    text: &str,
    access: &FilesystemAccess,
    reason: &str,
) -> Result<String, ProjectError> {
    let standard = reason == FilesystemAccess::Home.default_reason();

    edit_chassis(text, |chassis, inline| {
        let (flatpak, _) = child_table(chassis, FLATPAK_KEY, inline)?;

        if *access == FilesystemAccess::Home && standard {
            flatpak.remove(FILESYSTEM_KEY);
            flatpak.remove(REASON_KEY);
        } else {
            let filesystem = match access {
                FilesystemAccess::Home => value("home"),
                FilesystemAccess::Host => value("host"),
                FilesystemAccess::None => value("none"),
                FilesystemAccess::Folders(folders) => {
                    value(folders.iter().map(String::as_str).collect::<Array>())
                }
            };

            flatpak.insert(FILESYSTEM_KEY, filesystem);
            flatpak.insert(REASON_KEY, value(reason));
        }

        if flatpak.is_empty() {
            chassis.remove(FLATPAK_KEY);
        }

        Ok(())
    })
}

impl Project {
    /// Reads the file chooser, the Flatpak, and the [run](super::run) settings again, as
    /// `Cargo.toml` may have been edited by hand since the project was opened.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the settings match the file.
    ///
    /// # Errors
    ///
    /// [`ProjectError`] if `Cargo.toml` cannot be read or a setting cannot be used; the settings
    /// stay as they were.
    pub(crate) fn reload_settings(&mut self) -> Result<(), ProjectError> {
        let package = Package::read(self.storage.as_ref(), Path::new("Cargo.toml"))?;

        self.package.file_chooser = package.file_chooser;
        self.package.flatpak = package.flatpak;
        self.package.run = package.run;
        Ok(())
    }

    /// Chooses which file chooser the project's application shows: saves the choice in
    /// `Cargo.toml` (see [`settings`](super::settings)) and keeps the rest of the file as it was.
    /// The generated code follows at the next [`generate`](crate::cli::generate).
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    ///
    /// # Returns
    ///
    /// `Ok(())` once `Cargo.toml` is written.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if `Cargo.toml` is not TOML or its Chassis settings are not a
    /// table, and [`ProjectError::Io`] if it cannot be read or written.
    pub fn set_file_chooser(&mut self, style: FileChooserStyle) -> Result<(), ProjectError> {
        let rel = Path::new("Cargo.toml");
        let text = write_file_chooser(&self.read_string(rel)?, style)?;

        self.write(rel, text.as_bytes())?;
        self.package.file_chooser = style;
        Ok(())
    }

    /// Chooses which of the user's files a Flatpak of the application sees, and says why: saves
    /// both in `Cargo.toml` (see [`settings`](super::settings)) and keeps the rest of the file as
    /// it was.  The next Flatpak follows.
    ///
    /// # Arguments
    ///
    /// * `access` - The access.
    /// * `reason` - Why the application needs it, in one line; empty for the choice's own
    ///   [reason](FilesystemAccess::default_reason).
    ///
    /// # Returns
    ///
    /// `Ok(())` once `Cargo.toml` is written.
    ///
    /// # Errors
    ///
    /// [`ProjectError::Manifest`] if the choice needs a reason and has none, names a folder
    /// Flatpak does not know, or `Cargo.toml` cannot hold it; and [`ProjectError::Io`] if the file
    /// cannot be read or written.
    pub fn set_filesystem(
        &mut self,
        access: FilesystemAccess,
        reason: &str,
    ) -> Result<(), ProjectError> {
        let mut settings = FlatpakSettings {
            filesystem: access,
            reason: reason.to_string(),
            ..self.package.flatpak.clone()
        };

        if let Some(message) = settings.problem() {
            return Err(ProjectError::Manifest { message });
        }

        settings.reason = settings.justification();

        let rel = Path::new("Cargo.toml");
        let text = write_filesystem(
            &self.read_string(rel)?,
            &settings.filesystem,
            &settings.reason,
        )?;

        self.write(rel, text.as_bytes())?;
        self.package.flatpak = settings;
        Ok(())
    }
}
