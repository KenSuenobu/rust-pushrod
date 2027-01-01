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

//! # Resources
//!
//! The runtime resource manager.  A [`Resources`] holds one or more loaded resource files
//! ([`ResourceSet`]s) and gets forms, strings, images, icons, files, menus, and alerts out of
//! them by typed ID ([`id`]): an ID of one kind cannot be used as another, so asking for an image
//! with a string's ID does not compile.  Image lists ([`image_list`]) are named sets of icons that
//! buttons, menus, toolbars and lists take icons from by name.
//!
//! Sets stack: [`Resources::with_fallback`] adds a lower-priority set, and every lookup searches
//! the sets in order, so an application set overrides defaults shipped by a library set.
//!
//! A resource file may carry translations of its strings ([`Translation`](crate::form::Translation)).
//! [`Resources::load_localized`] and [`Resources::from_bytes_localized`] load it in one language,
//! chosen at startup: strings, alerts, and forms then show that language's text, and a string
//! with no translation shows its default text.
//!
//! ```
//! use pushrod::form::{FormFile, Translation};
//! use pushrod::resource::{Resources, StringId};
//!
//! let mut file = FormFile::new();
//! let hello = file.resources.strings.add("HELLO", "Hello".to_string()).unwrap();
//! let mut french = Translation::new("fr");
//!
//! french.strings.insert(hello, "Bonjour".to_string());
//! file.resources.translations.push(french);
//!
//! let bytes = file.to_bytes().unwrap();
//! let resources = Resources::from_bytes_localized(&bytes, "fr").unwrap();
//! assert_eq!(resources.string(StringId(hello)), Some("Bonjour"));
//! ```
//!
//! ```
//! use pushrod::form::FormFile;
//! use pushrod::resource::{Resources, StringId};
//!
//! let mut file = FormFile::new();
//! let hello = file.resources.strings.add("HELLO", "Hello".to_string()).unwrap();
//!
//! let resources = Resources::from_bytes(&file.to_bytes().unwrap()).unwrap();
//! assert_eq!(resources.string(StringId(hello)), Some("Hello"));
//! assert_eq!(resources.find::<StringId>("HELLO"), Some(StringId(hello)));
//! ```
//!
//! An [`Engine`](crate::engine::Engine) owns the set it is given with
//! [`Engine::set_resources`](crate::engine::Engine::set_resources), emits
//! [`EngineEvent::ResourcesLoaded`](crate::event::EngineEvent::ResourcesLoaded) and
//! [`EngineEvent::ResourcesFreed`](crate::event::EngineEvent::ResourcesFreed), and builds forms
//! with [`Engine::load_resource_form`](crate::engine::Engine::load_resource_form).

pub mod id;
pub mod image_list;
pub mod set;

pub use id::{AlertId, FileId, FormId, FormIndex, IconId, ImageId, ImageListId, MenuId, StringId};
pub use image_list::{ImageList, ListIcon, icon};
pub use set::{IconHandle, ImageHandle, ResourceSet};

use crate::error::{Error, Result};
use crate::form::{AlertResource, FormFile, MenuResource};

/// Keeps [`ResourceKind`] implemented only by this crate's ID types.
mod sealed {
    /// The supertrait that seals [`ResourceKind`](super::ResourceKind).
    pub trait Sealed {}
}

/// A resource ID type that can be looked up by name.
///
/// The trait is sealed: only the ID types in [`id`] implement it, so a later release can add a
/// resource kind or a method without breaking anyone.
pub trait ResourceKind: Sized + sealed::Sealed {
    /// Finds the ID of the resource with a name in one set.
    ///
    /// # Arguments
    ///
    /// * `set` - The set to search.
    /// * `name` - The resource's name.
    ///
    /// # Returns
    ///
    /// The ID, or `None` if the set has no such resource.
    fn find_in(set: &ResourceSet, name: &str) -> Option<Self>;
}

/// Implements [`ResourceKind`] for an ID type from the form file table that holds it.
///
/// # Arguments
///
/// * `$id` - The ID type.
/// * `$table` - The table field of the file's resources.
macro_rules! kind_by_name {
    ($($id:ident => $table:ident),+ $(,)?) => {$(
        impl sealed::Sealed for $id {}

        impl ResourceKind for $id {
            /// Looks the named resource up in this kind's table of the set's file.
            ///
            /// # Arguments
            ///
            /// * `set` - The resource set to search.
            /// * `name` - The resource name.
            ///
            /// # Returns
            ///
            /// The ID, or `None` if the table has no such name.
            fn find_in(set: &ResourceSet, name: &str) -> Option<Self> {
                set.file().resources.$table.by_name(name).map(|e| $id(e.id))
            }
        }
    )+};
}

kind_by_name!(
    StringId => strings,
    ImageId => images,
    IconId => icons,
    FileId => files,
    MenuId => menus,
    AlertId => alerts,
    ImageListId => image_lists,
);

impl sealed::Sealed for FormId {}

impl ResourceKind for FormId {
    /// Looks the named form up in the set's file; a form's ID is its stable form ID.
    ///
    /// # Arguments
    ///
    /// * `set` - The resource set to search.
    /// * `name` - The form name.
    ///
    /// # Returns
    ///
    /// The ID, or `None` if the file has no such form.
    fn find_in(set: &ResourceSet, name: &str) -> Option<Self> {
        set.file()
            .forms
            .iter()
            .find(|f| f.name == name)
            .map(|f| FormId(f.id))
    }
}

/// The environment variable that names the resource file [`Resources::load_dev`] reads in a
/// debug build, in place of the path it is given.
const DEV_PATH_VARIABLE: &str = "PUSHROD_RESOURCES";

/// Where [`Resources::load_dev`] read the resource file from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceSource {
    /// The file on disk, at this path.
    Disk(std::path::PathBuf),
    /// The copy built into the executable.
    Embedded,
}

/// The loaded resource sets of an application, searched in order.
#[derive(Debug, Default)]
pub struct Resources {
    sets: Vec<ResourceSet>,
}

impl Resources {
    /// Creates a manager with no sets.
    ///
    /// # Returns
    ///
    /// An empty manager; every lookup finds nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a resource file.
    ///
    /// # Arguments
    ///
    /// * `path` - The resource file.
    ///
    /// # Returns
    ///
    /// A manager holding the file's set.
    ///
    /// # Errors
    ///
    /// [`Error::FormFile`] if the file cannot be read or is
    /// malformed.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self> {
        Ok(Self {
            sets: vec![ResourceSet::load(path)?],
        })
    }

    /// Loads a resource file embedded in the executable.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file's contents, usually `include_bytes!("app.prsc")`.
    ///
    /// # Returns
    ///
    /// A manager holding the set; it gives the same results as [`load`](Resources::load).
    ///
    /// # Errors
    ///
    /// [`Error::FormFile`] if the bytes are malformed.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Ok(Self {
            sets: vec![ResourceSet::from_bytes(bytes)?],
        })
    }

    /// Loads the resource file for development: from disk in a debug build, so an edit reaches
    /// the application without rebuilding it, and from the copy embedded in the executable
    /// otherwise.
    ///
    /// In a debug build the file is read from the path in the `PUSHROD_RESOURCES` environment
    /// variable when it is set, and from `path` when it is not.  If that file does not exist, a
    /// warning is logged and the embedded copy is used.  A release build (one without debug
    /// assertions) never looks at the disk or at `PUSHROD_RESOURCES`.
    ///
    /// # Arguments
    ///
    /// * `path` - The resource file, usually the project's `.prsc` file next to `Cargo.toml`:
    ///   `concat!(env!("CARGO_MANIFEST_DIR"), "/app.prsc")`.
    /// * `embedded` - The copy built into the program, usually `include_bytes!("../app.prsc")`.
    ///
    /// # Returns
    ///
    /// A manager holding the file's set, and which of the two it was read from.
    ///
    /// # Errors
    ///
    /// [`Error::FormFile`] if the file that was read, from disk or embedded, is malformed or
    /// cannot be read for a reason other than being missing.  A malformed file on disk is an
    /// error and does not fall back, so a mistake in an edit is seen.
    pub fn load_dev(
        path: impl AsRef<std::path::Path>,
        embedded: &[u8],
    ) -> Result<(Self, ResourceSource)> {
        if !cfg!(debug_assertions) {
            return Ok((Self::from_bytes(embedded)?, ResourceSource::Embedded));
        }

        let path = std::env::var_os(DEV_PATH_VARIABLE)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| path.as_ref().to_path_buf());

        match std::fs::read(&path) {
            Ok(bytes) => {
                let name = path.display().to_string();
                let resources = Self::from_bytes(&bytes).map_err(|e| match e {
                    Error::FormFile { message, .. } => Error::form_file(name, message),
                    other => other,
                })?;

                Ok((resources, ResourceSource::Disk(path)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                log::warn!(
                    "[resource::load_dev] {} not found; using the embedded resource file",
                    path.display()
                );

                Ok((Self::from_bytes(embedded)?, ResourceSource::Embedded))
            }
            Err(e) => Err(Error::form_file(path.display().to_string(), e.to_string())),
        }
    }

    /// Loads a resource file in a language: each string shows its translation into the
    /// language where the file has one ([`FormFile::localized`]), and its default text
    /// otherwise.
    ///
    /// # Arguments
    ///
    /// * `path` - The resource file.
    /// * `language` - The language's tag, such as `fr`, for example the engine locale's
    ///   [`language`](crate::locale::Locale::language).
    ///
    /// # Returns
    ///
    /// A manager holding the file's set, in that language.
    ///
    /// # Errors
    ///
    /// [`Error::FormFile`] if the file cannot be read or is
    /// malformed.
    pub fn load_localized(path: impl AsRef<std::path::Path>, language: &str) -> Result<Self> {
        let path = path.as_ref();
        let name = path.display().to_string();
        let bytes = std::fs::read(path).map_err(|e| Error::form_file(&name, e.to_string()))?;

        Self::from_bytes_localized(&bytes, language).map_err(|e| match e {
            Error::FormFile { message, .. } => Error::form_file(name, message),
            other => other,
        })
    }

    /// Loads a resource file embedded in the executable, in a language (see
    /// [`load_localized`](Resources::load_localized)).
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file's contents, usually `include_bytes!("app.prsc")`.
    /// * `language` - The language's tag, such as `fr`.
    ///
    /// # Returns
    ///
    /// A manager holding the set, in that language.
    ///
    /// # Errors
    ///
    /// [`Error::FormFile`] if the bytes are malformed.
    pub fn from_bytes_localized(bytes: &[u8], language: &str) -> Result<Self> {
        let file =
            FormFile::from_bytes(bytes).map_err(|e| Error::form_file("<bytes>", e.to_string()))?;

        Ok(Self {
            sets: vec![ResourceSet::from_file(file.localized(language))?],
        })
    }

    /// Adds every set of `other` after this manager's own, as lower-priority fallbacks.
    ///
    /// # Arguments
    ///
    /// * `other` - The sets to add, searched after the ones already here.
    ///
    /// # Returns
    ///
    /// The combined manager.
    pub fn with_fallback(mut self, other: Resources) -> Self {
        self.sets.extend(other.sets);
        self
    }

    /// Returns how many sets are loaded.
    ///
    /// # Returns
    ///
    /// The number of sets.
    pub fn sets(&self) -> usize {
        self.sets.len()
    }

    /// Returns the sets in search order.
    ///
    /// # Returns
    ///
    /// An iterator over the sets, highest priority first.
    pub fn iter(&self) -> std::slice::Iter<'_, ResourceSet> {
        self.sets.iter()
    }

    /// Finds the first set that has a form, and the form's name.
    ///
    /// # Arguments
    ///
    /// * `id` - The form's ID.
    ///
    /// # Returns
    ///
    /// The set and the form's name, or `None` if no set has the form.
    pub fn form(&self, id: FormId) -> Option<(&ResourceSet, &str)> {
        self.sets
            .iter()
            .find_map(|set| set.form_name(id).map(|name| (set, name)))
    }

    /// Returns a string.
    ///
    /// # Arguments
    ///
    /// * `id` - The string's ID.
    ///
    /// # Returns
    ///
    /// The text from the first set that has it, or `None`.
    pub fn string(&self, id: StringId) -> Option<&str> {
        self.sets.iter().find_map(|set| set.string(id))
    }

    /// Returns an image.
    ///
    /// # Arguments
    ///
    /// * `id` - The image's ID.
    ///
    /// # Returns
    ///
    /// A shared handle from the first set that has it, or `None`.
    pub fn image(&self, id: ImageId) -> Option<ImageHandle> {
        self.sets.iter().find_map(|set| set.image(id))
    }

    /// Returns an icon.
    ///
    /// # Arguments
    ///
    /// * `id` - The icon's ID.
    ///
    /// # Returns
    ///
    /// The icon from the first set that has it, or `None`.
    pub fn icon(&self, id: IconId) -> Option<IconHandle> {
        self.sets.iter().find_map(|set| set.icon(id))
    }

    /// Returns an image list.
    ///
    /// # Arguments
    ///
    /// * `id` - The image list's ID.
    ///
    /// # Returns
    ///
    /// The list from the first set that has it, or `None`.  Call
    /// [`ImageList::install`] to make its icons available to [`icon`] references.
    pub fn image_list(&self, id: ImageListId) -> Option<&ImageList> {
        self.sets.iter().find_map(|set| set.image_list(id))
    }

    /// Returns a file's bytes.
    ///
    /// # Arguments
    ///
    /// * `id` - The file's ID.
    ///
    /// # Returns
    ///
    /// The bytes from the first set that has the file, or `None`.
    pub fn file(&self, id: FileId) -> Option<&[u8]> {
        self.sets.iter().find_map(|set| set.file_data(id))
    }

    /// Returns a menu.
    ///
    /// # Arguments
    ///
    /// * `id` - The menu's ID.
    ///
    /// # Returns
    ///
    /// The menu from the first set that has it, or `None`.
    pub fn menu(&self, id: MenuId) -> Option<&MenuResource> {
        self.sets.iter().find_map(|set| set.menu(id))
    }

    /// Returns an alert.
    ///
    /// # Arguments
    ///
    /// * `id` - The alert's ID.
    ///
    /// # Returns
    ///
    /// The alert from the first set that has it, or `None`.
    pub fn alert(&self, id: AlertId) -> Option<&AlertResource> {
        self.sets.iter().find_map(|set| set.alert(id))
    }

    /// Finds a resource's ID by name, for tools and debugging; applications use the generated
    /// constants.
    ///
    /// # Arguments
    ///
    /// * `name` - The resource's name.
    ///
    /// # Returns
    ///
    /// The ID from the first set that has a resource of that kind and name, or `None`.
    pub fn find<K: ResourceKind>(&self, name: &str) -> Option<K> {
        self.sets.iter().find_map(|set| K::find_in(set, name))
    }
}
