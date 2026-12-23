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

//! # Managing resources
//!
//! Adds, renames, duplicates, and deletes the resources of an open resource file, and names
//! each one's generated ID constant.  Every function works on the [`FormFile`] in memory; the
//! [main window](crate::app) wraps each change in an undoable command, and Save writes the file
//! and brings the files on disk along ([`crate::project::io::save_project`]).
//!
//! | Operation | Forms | The other kinds |
//! |---|---|---|
//! | [`add`] | an empty 640 by 480 form | an empty value (an icon uses the first image) |
//! | [`rename`] | keeps the form's ID; Save renames its handler file and module | keeps the ID |
//! | [`duplicate`] | copies the widgets and their ID symbols | copies the value |
//! | [`delete`] | the handler file is kept | refused while an icon or alert uses it |
//!
//! **IDs** are assigned once and never reused or renumbered: a renamed resource keeps its ID,
//! and adding or deleting one changes no other ID.  A **name** must be an identifier (a letter,
//! then letters, digits, and `_`), unique within its kind, and must not become the same Rust
//! constant (or, for a form, module) as another name of its kind.
//!
//! ```mermaid
//! flowchart LR
//!     name[Name typed] --> check[validate_name]
//!     check -->|ok| op[add, rename, duplicate, delete]
//!     check -->|refused| why[ResourceError says why]
//!     op --> file[FormFile in memory]
//!     file --> save[Save: resource file, handler files, generated code]
//! ```

use pushrod::form::codegen::{constant_name, module_name};
use pushrod::form::resources::{FileResource, IconResource, MenuKind, MenuResource, ResourceTable};
use pushrod::form::{FormFile, NO_OBJECT, ObjectRecord, SymbolKind};

use super::io::{FORM_HEIGHT, FORM_ROOT_TYPE, FORM_WIDTH};

/// The kinds of resource Chassis manages, in the project drawer's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// Forms: windows and dialogs, edited in the Designer.
    Forms,
    /// Menus: menu bars and pop-up menus.
    Menus,
    /// Strings: the string table.
    Strings,
    /// Images: pictures.
    Images,
    /// Icons: pictures with a caption.
    Icons,
    /// Files: any other file bundled with the program.
    Files,
}

impl ResourceKind {
    /// Every kind, in the drawer's order, top to bottom.
    pub const ALL: [ResourceKind; 6] = [
        ResourceKind::Forms,
        ResourceKind::Menus,
        ResourceKind::Strings,
        ResourceKind::Images,
        ResourceKind::Icons,
        ResourceKind::Files,
    ];

    /// Returns the kind's plural title, as the drawer shows it.
    ///
    /// # Returns
    ///
    /// `Forms`, `Menus`, `Strings`, `Images`, `Icons`, or `Files`.
    pub fn title(self) -> &'static str {
        match self {
            ResourceKind::Forms => "Forms",
            ResourceKind::Menus => "Menus",
            ResourceKind::Strings => "Strings",
            ResourceKind::Images => "Images",
            ResourceKind::Icons => "Icons",
            ResourceKind::Files => "Files",
        }
    }

    /// Returns one resource of this kind, in words.
    ///
    /// # Returns
    ///
    /// `form`, `menu`, `string`, `image`, `icon`, or `file`.
    pub fn noun(self) -> &'static str {
        match self {
            ResourceKind::Forms => "form",
            ResourceKind::Menus => "menu",
            ResourceKind::Strings => "string",
            ResourceKind::Images => "image",
            ResourceKind::Icons => "icon",
            ResourceKind::Files => "file",
        }
    }

    /// Returns the generated module that holds this kind's ID constants.
    ///
    /// # Returns
    ///
    /// `forms`, `menus`, `strings`, `images`, `icons`, or `files`.
    pub fn module(self) -> &'static str {
        match self {
            ResourceKind::Forms => "forms",
            ResourceKind::Menus => "menus",
            ResourceKind::Strings => "strings",
            ResourceKind::Images => "images",
            ResourceKind::Icons => "icons",
            ResourceKind::Files => "files",
        }
    }
}

/// Why a resource operation was refused.  The message is a sentence for the status bar or an
/// alert, such as `A string named SAVE_FAILED already exists`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceError(pub String);

impl std::fmt::Display for ResourceError {
    /// Writes the message.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ResourceError {}

/// Builds a refusal.
///
/// # Arguments
///
/// * `message` - Why.
///
/// # Returns
///
/// The error, as an `Err`.
fn refuse<T>(message: impl Into<String>) -> Result<T, ResourceError> {
    Err(ResourceError(message.into()))
}

/// Returns the names of a file's resources of one kind.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
///
/// # Returns
///
/// The names, in the file's order.
pub fn names(file: &FormFile, kind: ResourceKind) -> Vec<String> {
    /// The names of a table's entries.
    fn of<T>(table: &ResourceTable<T>) -> Vec<String> {
        table.iter().map(|e| e.name.clone()).collect()
    }

    let res = &file.resources;

    match kind {
        ResourceKind::Forms => file.forms.iter().map(|f| f.name.clone()).collect(),
        ResourceKind::Menus => of(&res.menus),
        ResourceKind::Strings => of(&res.strings),
        ResourceKind::Images => of(&res.images),
        ResourceKind::Icons => of(&res.icons),
        ResourceKind::Files => of(&res.files),
    }
}

/// Returns the stable ID of a resource.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The resource's name.
///
/// # Returns
///
/// The ID, or `None` if the file has no such resource.
pub fn id_of(file: &FormFile, kind: ResourceKind, name: &str) -> Option<u32> {
    let res = &file.resources;

    match kind {
        ResourceKind::Forms => file.forms.iter().find(|f| f.name == name).map(|f| f.id),
        ResourceKind::Menus => res.menus.by_name(name).map(|e| e.id),
        ResourceKind::Strings => res.strings.by_name(name).map(|e| e.id),
        ResourceKind::Images => res.images.by_name(name).map(|e| e.id),
        ResourceKind::Icons => res.icons.by_name(name).map(|e| e.id),
        ResourceKind::Files => res.files.by_name(name).map(|e| e.id),
    }
}

/// Returns a resource's generated ID constant, as code names it.
///
/// # Arguments
///
/// * `kind` - The kind.
/// * `name` - The resource's name.
///
/// # Returns
///
/// The constant's path, such as `ids::images::LOGO` or `ids::forms::CONTACT_DIALOG`.
///
/// # Errors
///
/// A [`ResourceError`] if the name does not make a Rust constant.
pub fn id_constant(kind: ResourceKind, name: &str) -> Result<String, ResourceError> {
    let constant = constant_name(name).map_err(|e| ResourceError(e.to_string()))?;

    Ok(format!("ids::{}::{constant}", kind.module()))
}

/// Returns whether a name is an identifier: an ASCII letter, then ASCII letters, digits, and
/// underscores.
///
/// # Arguments
///
/// * `name` - The name.
///
/// # Returns
///
/// `true` for an identifier.
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();

    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Checks a new name for a resource: an identifier, unique within its kind, and not the same
/// Rust constant (or, for a form, module) as another resource of its kind.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The new name.
/// * `except` - The resource being renamed, which may keep its own name's constant; `None` for
///   a new resource.
///
/// # Returns
///
/// `Ok(())` when the name can be used.
///
/// # Errors
///
/// A [`ResourceError`] saying why it cannot.
pub fn validate_name(
    file: &FormFile,
    kind: ResourceKind,
    name: &str,
    except: Option<&str>,
) -> Result<(), ResourceError> {
    let noun = kind.noun();

    if !is_identifier(name) {
        return refuse(format!(
            "`{name}` is not an identifier: use a letter, then letters, digits, or _"
        ));
    }

    let constant = constant_name(name).map_err(|e| ResourceError(e.to_string()))?;
    let module = if kind == ResourceKind::Forms {
        Some(module_name(name).map_err(|e| ResourceError(e.to_string()))?)
    } else {
        None
    };

    for other in names(file, kind) {
        if Some(other.as_str()) == except {
            continue;
        }

        if other == name {
            let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "An"
            } else {
                "A"
            };

            return refuse(format!("{article} {noun} named {name} already exists"));
        }

        if constant_name(&other).is_ok_and(|c| c == constant) {
            return refuse(format!(
                "{name} and {other} would both be the constant {constant}"
            ));
        }

        if let Some(module) = &module
            && module_name(&other).is_ok_and(|m| &m == module)
        {
            return refuse(format!(
                "{name} and {other} would both be the module {module}"
            ));
        }
    }

    Ok(())
}

/// Adds a resource with an empty value: a 640 by 480 form, an empty string, image, file, or
/// menu bar, or an icon showing the first image.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The new resource's name.
///
/// # Returns
///
/// The new resource's ID.
///
/// # Errors
///
/// A [`ResourceError`] if the name is refused ([`validate_name`]), or for an icon when the file
/// has no image for it to show.
pub fn add(file: &mut FormFile, kind: ResourceKind, name: &str) -> Result<u32, ResourceError> {
    validate_name(file, kind, name, None)?;

    let res = &mut file.resources;
    let added = match kind {
        ResourceKind::Forms => {
            let mut root = ObjectRecord::new(FORM_ROOT_TYPE);

            root.width = FORM_WIDTH;
            root.height = FORM_HEIGHT;

            let root = file.add_object(None, root);

            return Ok(file.add_form(name, root));
        }
        ResourceKind::Menus => res
            .menus
            .add(name, MenuResource::new(MenuKind::Bar, Vec::new())),
        ResourceKind::Strings => res.strings.add(name, String::new()),
        ResourceKind::Images => res.images.add(name, Vec::new()),
        ResourceKind::Icons => {
            let Some(image) = res.images.iter().next().map(|e| e.id) else {
                return refuse("An icon shows an image: add an image first");
            };

            res.icons
                .add(name, IconResource::new(image, None, None, String::new()))
        }
        ResourceKind::Files => res.files.add(
            name,
            FileResource::new("application/octet-stream".to_string(), Vec::new()),
        ),
    };

    added.map_err(|e| ResourceError(e.to_string()))
}

/// Renames an entry of a table, keeping its ID and its place.
///
/// # Arguments
///
/// * `table` - The table.
/// * `old` - The current name.
/// * `new` - The new name.
///
/// # Returns
///
/// `Ok(())` once renamed.
///
/// # Errors
///
/// A [`ResourceError`] if `old` is not in the table or the table refuses `new`.
fn rename_entry<T>(
    table: &mut ResourceTable<T>,
    old: &str,
    new: &str,
) -> Result<(), ResourceError> {
    let Some((index, id)) = table
        .iter()
        .enumerate()
        .find(|(_, e)| e.name == old)
        .map(|(i, e)| (i, e.id))
    else {
        return refuse(format!("There is no {old}"));
    };
    let Some(entry) = table.remove(id) else {
        return refuse(format!("There is no {old}"));
    };

    table
        .insert_with_id(id, new, entry.value)
        .map_err(|e| ResourceError(e.to_string()))?;
    table.move_to(id, index);
    Ok(())
}

/// Renames a resource.  It keeps its ID; for a form, Save renames its handler file and module
/// and the generated code.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `old` - The current name.
/// * `new` - The new name.
///
/// # Returns
///
/// `Ok(())` once renamed (also when `new` is `old`).
///
/// # Errors
///
/// A [`ResourceError`] if there is no such resource or the new name is refused
/// ([`validate_name`]).
pub fn rename(
    file: &mut FormFile,
    kind: ResourceKind,
    old: &str,
    new: &str,
) -> Result<(), ResourceError> {
    if id_of(file, kind, old).is_none() {
        return refuse(format!("There is no {} named {old}", kind.noun()));
    }

    if old == new {
        return Ok(());
    }

    validate_name(file, kind, new, Some(old))?;

    let res = &mut file.resources;

    match kind {
        ResourceKind::Forms => {
            if let Some(form) = file.forms.iter_mut().find(|f| f.name == old) {
                form.name = new.to_string();
            }

            Ok(())
        }
        ResourceKind::Menus => rename_entry(&mut res.menus, old, new),
        ResourceKind::Strings => rename_entry(&mut res.strings, old, new),
        ResourceKind::Images => rename_entry(&mut res.images, old, new),
        ResourceKind::Icons => rename_entry(&mut res.icons, old, new),
        ResourceKind::Files => rename_entry(&mut res.files, old, new),
    }
}

/// Returns the name a copy of a resource gets: the name with `Copy` (or `_COPY`, for a name in
/// capitals) after it, then a number from 2 until the name is free.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The original's name.
///
/// # Returns
///
/// A name [`validate_name`] accepts, such as `ContactDialogCopy` or `SAVE_FAILED_COPY2`.
pub fn copy_name(file: &FormFile, kind: ResourceKind, name: &str) -> String {
    let suffix = if name.chars().any(|c| c.is_ascii_lowercase()) {
        "Copy"
    } else {
        "_COPY"
    };
    let base = format!("{name}{suffix}");

    std::iter::once(base.clone())
        .chain((2u32..).map(|n| format!("{base}{n}")))
        .find(|candidate| validate_name(file, kind, candidate, None).is_ok())
        .unwrap_or(base)
}

/// Copies a form's tree of objects as a new root, with the ID symbols of its objects.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `source` - The object to copy.
/// * `parent` - The new copy's parent, or `None` for a root.
///
/// # Returns
///
/// The copy's object number.
fn copy_tree(file: &mut FormFile, source: u32, parent: Option<u32>) -> u32 {
    let record = file.objects[source as usize].clone();
    let copy = file.add_object(parent, record);
    let symbols: Vec<String> = file
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Id && s.id == source)
        .map(|s| s.name.clone())
        .collect();

    for symbol in symbols {
        file.add_symbol(SymbolKind::Id, copy, &symbol);
    }

    for child in file.children(source) {
        copy_tree(file, child, Some(copy));
    }

    copy
}

/// Duplicates a resource under the name [`copy_name`] picks, after the last of its kind.  A
/// form's copy has the same widgets and ID symbols, and no handler file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The original's name.
///
/// # Returns
///
/// The copy's name.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such resource.
pub fn duplicate(
    file: &mut FormFile,
    kind: ResourceKind,
    name: &str,
) -> Result<String, ResourceError> {
    let Some(id) = id_of(file, kind, name) else {
        return refuse(format!("There is no {} named {name}", kind.noun()));
    };
    let copy = copy_name(file, kind, name);
    let res = &mut file.resources;
    let added = match kind {
        ResourceKind::Forms => {
            let root = file.form_by_id(id).map_or(NO_OBJECT, |f| f.root);
            let root = copy_tree(file, root, None);

            file.add_form(&copy, root);
            Ok(0)
        }
        ResourceKind::Menus => {
            let value = res.menus.get(id).map(|e| e.value.clone());

            value.map_or(Ok(0), |v| res.menus.add(&copy, v))
        }
        ResourceKind::Strings => {
            let value = res.strings.get(id).map(|e| e.value.clone());
            let added = value.map_or(Ok(0), |v| res.strings.add(&copy, v));

            if let Ok(copy_id) = added {
                super::languages::copy_string(file, id, copy_id);
            }

            added
        }
        ResourceKind::Images => {
            let value = res.images.get(id).map(|e| e.value.clone());

            value.map_or(Ok(0), |v| res.images.add(&copy, v))
        }
        ResourceKind::Icons => {
            let value = res.icons.get(id).map(|e| e.value.clone());

            value.map_or(Ok(0), |v| res.icons.add(&copy, v))
        }
        ResourceKind::Files => {
            let value = res.files.get(id).map(|e| e.value.clone());

            value.map_or(Ok(0), |v| res.files.add(&copy, v))
        }
    };

    added.map_err(|e| ResourceError(e.to_string()))?;
    Ok(copy)
}

/// Returns what uses a resource, so it cannot be deleted: the icons, image lists, and widgets that show an
/// image ([`images::widget_users`](crate::editors::images::widget_users)), the widgets that show
/// an icon ([`icons::widget_users`](crate::editors::icons::widget_users)), and the alerts whose
/// title, message, or buttons are a string and the widgets whose properties refer to it
/// ([`strings::widget_users`](crate::editors::strings::widget_users)), and the forms derived
/// from a form ([`inheritance::derived_users`](crate::designer::inheritance::derived_users)).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The resource's name.
///
/// # Returns
///
/// The users' descriptions, such as `icon APP_ICON`, `widget OK_BUTTON (text)`, or
/// `form OrderDialog`; empty when
/// nothing uses it.
pub fn users(file: &FormFile, kind: ResourceKind, name: &str) -> Vec<String> {
    let Some(id) = id_of(file, kind, name) else {
        return Vec::new();
    };
    let res = &file.resources;

    match kind {
        ResourceKind::Images => res
            .icons
            .iter()
            .filter(|e| [Some(e.value.image), e.value.mask, e.value.selected].contains(&Some(id)))
            .map(|e| format!("icon {}", e.name))
            .chain(
                res.image_lists
                    .iter()
                    .filter(|e| {
                        e.value
                            .icons
                            .iter()
                            .any(|i| i.image == id || i.image_2x == Some(id))
                    })
                    .map(|e| format!("image list {}", e.name)),
            )
            .chain(crate::editors::images::widget_users(file, name))
            .collect(),
        ResourceKind::Icons => crate::editors::icons::widget_users(file, name),
        ResourceKind::Forms => crate::designer::inheritance::derived_users(file, id),
        ResourceKind::Strings => res
            .alerts
            .iter()
            .filter(|e| {
                e.value.title == id || e.value.message == id || e.value.buttons.contains(&id)
            })
            .map(|e| format!("alert {}", e.name))
            .chain(crate::editors::strings::widget_users(file, name))
            .collect(),
        _ => Vec::new(),
    }
}

/// Deletes a resource.  No other resource's ID changes, and its own ID is never given out
/// again.  A form's widgets stay in the object table (so no object number changes), and its
/// handler file is kept: Chassis never deletes the developer's code.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `kind` - The kind.
/// * `name` - The resource's name.
///
/// # Returns
///
/// `Ok(())` once deleted.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such resource, or an icon, image list, alert, or widget still uses
/// it ([`users`]).
pub fn delete(file: &mut FormFile, kind: ResourceKind, name: &str) -> Result<(), ResourceError> {
    let Some(id) = id_of(file, kind, name) else {
        return refuse(format!("There is no {} named {name}", kind.noun()));
    };
    let users = users(file, kind, name);

    if !users.is_empty() {
        return refuse(format!(
            "{name} is used by {}; change or delete that first",
            users.join(", ")
        ));
    }

    let res = &mut file.resources;

    match kind {
        ResourceKind::Forms => {
            file.remove_form(name);
        }
        ResourceKind::Menus => {
            res.menus.remove(id);
        }
        ResourceKind::Strings => {
            res.strings.remove(id);
            super::languages::forget_string(file, id);
        }
        ResourceKind::Images => {
            res.images.remove(id);
        }
        ResourceKind::Icons => {
            res.icons.remove(id);
        }
        ResourceKind::Files => {
            res.files.remove(id);
        }
    }

    Ok(())
}
