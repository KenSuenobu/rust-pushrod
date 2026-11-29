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

//! # The image editor
//!
//! Opening an image from the project drawer shows the resource file's images in the editor
//! pane, in place of the Designer and Code tabs:
//!
//! ```text
//!   Panel (the page; hidden until an image is opened)
//!    ├── add      Button      Add      imports PNG files chosen in the file chooser
//!    ├── replace  Button      Replace  gives the selected image a new PNG file; its ID stays
//!    ├── rename   Button      Rename   asks for a new name
//!    ├── delete   Button      Delete   asks first; warns and keeps an image that is used
//!    ├── table    TableView   Name | ID | Size, one row per image, sortable
//!    └── side     Panel       the selected image at 1x and 2x, its name and size
//! ```
//!
//! PNG files dropped from the operating system onto the page, or onto the drawer's **Images**
//! section, are imported too: each becomes an image named after its file (`app-logo.png` is
//! `APP_LOGO`).  Every import, replacement, rename, and deletion is one step on the undo stack.
//!
//! ```mermaid
//! flowchart LR
//!     drop[PNG dropped on Images] --> import[Import: name from the file]
//!     add[Add: file chooser] --> import
//!     import --> table[Table: Name, ID, Size]
//!     table -->|select| preview[Preview at 1x and 2x]
//!     table -->|Replace or double-click| chooser[File chooser] --> replace[New bytes, same ID]
//!     replace --> widgets[Every widget and icon using the ID shows the new picture]
//!     table -->|Delete| used{Used by an icon or a widget?}
//!     used -->|yes| warn[Warning lists the users; nothing is deleted]
//!     used -->|no| confirm[Delete or Cancel]
//! ```
//!
//! A widget property can refer to an image instead of naming a file
//! ([`FormValue::ImageResource`]); the loader gives the widget a key that draws the image's
//! bytes ([`pushrod::image_data`]).  Because the widget holds the ID, replacing the image's file
//! changes every widget that shows it.  [`set_image_ref`] makes such a reference,
//! [`reference_label`] shows one as `@images.NAME`, and [`widget_users`] lists the widgets that
//! use an image.

use std::path::{Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::dnd::{DragPayload, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, FormValue};
use pushrod::geometry::Size;
use pushrod::image_data;
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::editors::page::{self, HEADER_H, MAX_VISIBLE_ROWS, Preview, ROW_H};
use crate::editors::{references, table};
use crate::project::resources::{self, ResourceError, ResourceKind, validate_name};
use crate::project_drawer::Section;
use crate::resource_commands::{self, NameRequest};

/// The file chooser's filter: PNG files only.
pub const PNG_FILTER: &str = "*.png";

/// What an image reference shows before the image's name: `@images.APP_LOGO`.
pub const REFERENCE_PREFIX: &str = "@images.";

/// The name given to an image whose file name has no letters or digits.
pub const DEFAULT_NAME: &str = "IMAGE";

/// The width of the Name column, in pixels.
const NAME_W: u32 = 200;

/// The width of the ID column, in pixels.
const ID_W: u32 = 60;

/// The width of the Size column, in pixels.
const SIZE_W: u32 = 100;

/// One image, as a row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRow {
    /// The image's ID, assigned once and never reused.
    pub id: u32,
    /// The image's name, an identifier such as `APP_LOGO`.
    pub name: String,
    /// The picture's size, or `None` when the image holds no PNG file (yet).
    pub size: Option<Size>,
}

impl ImageRow {
    /// Returns the row's cells, in column order.
    ///
    /// # Returns
    ///
    /// The name, the ID, and the size ([`size_label`]).
    pub fn cells(&self) -> Vec<String> {
        vec![
            self.name.clone(),
            self.id.to_string(),
            size_label(self.size),
        ]
    }
}

/// Returns how an image's size is shown: `32 × 16`, or `none` for an image with no picture.
///
/// # Arguments
///
/// * `size` - The size, if the image holds a PNG file.
///
/// # Returns
///
/// The label.
pub fn size_label(size: Option<Size>) -> String {
    size.map_or_else(|| "none".to_string(), |s| format!("{} × {}", s.w, s.h))
}

/// Returns the images to show, in ID order.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// One row per image.
pub fn rows(file: &FormFile) -> Vec<ImageRow> {
    let mut rows: Vec<ImageRow> = file
        .resources
        .images
        .iter()
        .map(|e| ImageRow {
            id: e.id,
            name: e.name.clone(),
            size: image_data::png_size(&e.value),
        })
        .collect();

    rows.sort_by_key(|row| row.id);
    rows
}

/// Turns a file name into an image name: the file's stem in capitals, with each run of other
/// characters a single `_`.  `app-logo.png` is `APP_LOGO`, `2x icon.png` is `IMAGE_2X_ICON`.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// An identifier; [`DEFAULT_NAME`] when the stem has no letters or digits.
pub fn base_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut name = String::new();

    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_uppercase());
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }

    let name = name.trim_end_matches('_').to_string();

    match name.chars().next() {
        None => DEFAULT_NAME.to_string(),
        Some(c) if !c.is_ascii_alphabetic() => format!("{DEFAULT_NAME}_{name}"),
        Some(_) => name,
    }
}

/// Returns a name for a new image that no other image has: `base`, else `base_2`, `base_3`,
/// and so on.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The name wanted.
///
/// # Returns
///
/// The name.
pub fn unused_name(file: &FormFile, base: &str) -> String {
    let free = |name: &str| validate_name(file, ResourceKind::Images, name, None).is_ok();

    if free(base) {
        return base.to_string();
    }

    (2..)
        .map(|n| format!("{base}_{n}"))
        .find(|name| free(name))
        .unwrap_or_default()
}

/// Reads a PNG file.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The file's bytes.
///
/// # Errors
///
/// A [`ResourceError`] if the file cannot be read or is not a PNG file.
pub fn read_png(path: &Path) -> Result<Vec<u8>, ResourceError> {
    let shown = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    );
    let data = std::fs::read(path).map_err(|e| ResourceError(format!("{shown}: {e}")))?;

    if !image_data::is_png(&data) {
        return Err(ResourceError(format!("{shown} is not a PNG file")));
    }

    Ok(data)
}

/// Adds a PNG file's bytes as a new image.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The name wanted; a number is added if another image has it ([`unused_name`]).
/// * `data` - The PNG file's bytes.
///
/// # Returns
///
/// The new image's name.
///
/// # Errors
///
/// A [`ResourceError`] if the bytes are not a PNG file, or the image table cannot take another
/// image.
pub fn import_bytes(
    file: &mut FormFile,
    base: &str,
    data: Vec<u8>,
) -> Result<String, ResourceError> {
    if !image_data::is_png(&data) {
        return Err(ResourceError(format!("{base} is not a PNG file")));
    }

    let name = unused_name(file, base);

    file.resources
        .images
        .add(&name, data)
        .map_err(|e| ResourceError(e.to_string()))?;
    Ok(name)
}

/// Imports a PNG file as a new image named after the file ([`base_name`]).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `path` - The PNG file.
///
/// # Returns
///
/// The new image's name.
///
/// # Errors
///
/// A [`ResourceError`] if the file cannot be read or is not a PNG file.
pub fn import(file: &mut FormFile, path: &Path) -> Result<String, ResourceError> {
    import_bytes(file, &base_name(path), read_png(path)?)
}

/// Gives an image a new picture.  Its name and ID stay the same, so every icon and widget that
/// uses it shows the new picture.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The image's name.
/// * `data` - The new PNG file's bytes.
///
/// # Returns
///
/// `Ok(())` once replaced.
///
/// # Errors
///
/// A [`ResourceError`] if there is no image with that name or the bytes are not a PNG file.
pub fn replace(file: &mut FormFile, name: &str, data: Vec<u8>) -> Result<(), ResourceError> {
    if !image_data::is_png(&data) {
        return Err(ResourceError(format!(
            "The new picture for {name} is not a PNG file"
        )));
    }

    let id = resources::id_of(file, ResourceKind::Images, name)
        .ok_or_else(|| ResourceError(format!("There is no image named {name}")))?;

    if let Some(value) = file.resources.images.get_mut(id) {
        *value = data;
    }

    Ok(())
}

/// Returns the key that draws an image: any painter given it as an image path draws the
/// image's bytes ([`pushrod::image_data`]).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `id` - The image's ID.
///
/// # Returns
///
/// The key and the picture's size, or `None` if there is no such image or it holds no PNG file.
pub fn picture(file: &FormFile, id: u32) -> Option<(String, Size)> {
    let data = &file.resources.images.get(id)?.value;
    let size = image_data::png_size(data)?;

    Some((image_data::register(data.as_slice()), size))
}

/// Returns how a reference to an image is shown, such as in the inspector.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `id` - The image's ID.
///
/// # Returns
///
/// `@images.NAME`, or `None` if no image has that ID.
pub fn reference_label(file: &FormFile, id: u32) -> Option<String> {
    file.resources
        .images
        .get(id)
        .map(|e| format!("{REFERENCE_PREFIX}{}", e.name))
}

/// Makes a widget's property refer to an image: the widget shows the image, and follows it when
/// the image is replaced.  Any earlier value of the property is replaced.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
/// * `property` - The property's name, such as `path`.
/// * `name` - The image's name.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such widget or image.
pub fn set_image_ref(
    file: &mut FormFile,
    object: u32,
    property: &str,
    name: &str,
) -> Result<(), ResourceError> {
    let id = resources::id_of(file, ResourceKind::Images, name)
        .ok_or_else(|| ResourceError(format!("There is no image named {name}")))?;

    references::set_property(file, object, property, FormValue::ImageResource(id))
}

/// Returns the widgets whose properties refer to an image.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The image's name.
///
/// # Returns
///
/// One description per property that refers to it, such as `widget LOGO (path)`.  Empty when no
/// widget uses it.
pub fn widget_users(file: &FormFile, name: &str) -> Vec<String> {
    let Some(id) = resources::id_of(file, ResourceKind::Images, name) else {
        return Vec::new();
    };

    references::widgets_using(file, |value| *value == FormValue::ImageResource(id))
}

/// The editor's model: whether it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImagesEditor {
    /// The editor is shown in place of the Designer and Code tabs.
    pub open: bool,
}

/// The IDs of the editor's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImagesEditorIds {
    /// The page, a child of the editor pane.
    pub root: WidgetId,
    /// The Add button.
    pub add: WidgetId,
    /// The Replace button.
    pub replace: WidgetId,
    /// The Rename button.
    pub rename: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The table of images.
    pub table: WidgetId,
    /// The side pane.
    pub side: WidgetId,
    /// The selected image's preview.
    pub preview: Preview,
}

/// Adds the editor's page to the editor pane, hidden.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
///
/// # Returns
///
/// The editor's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> ImagesEditorIds {
    let (root, buttons) = page::build_page(engine, pane, &["Add", "Replace", "Rename", "Delete"]);
    let table = TableView::new(VecTable::new(Vec::<[String; 3]>::new()))
        .row_height(ROW_H)
        .header_height(HEADER_H)
        .max_visible_rows(MAX_VISIBLE_ROWS)
        .column(TableColumn::new("Name", NAME_W))
        .column(TableColumn::new("ID", ID_W).align(TextJustify::Right))
        .column(TableColumn::new("Size", SIZE_W));
    let table = engine.add_child_widget(root, table);
    let side = page::build_side(engine, root);
    let preview = page::build_preview(engine, side, 0);

    ImagesEditorIds {
        root,
        add: buttons[0],
        replace: buttons[1],
        rename: buttons[2],
        delete: buttons[3],
        table,
        side,
        preview,
    }
}

/// Connects the editor's widgets to the application: the buttons, the table, and files dropped
/// on the page or on the drawer's Images section.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The editor's widgets.
/// * `drawer` - The drawer's Images section, which also takes dropped files.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ImagesEditorIds, drawer: Section) {
    engine.on_click(ids.add, |state: &mut ChassisState, ui| {
        choose_png(state, ui, None);
    });
    engine.on_click(ids.replace, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.images.table) {
            choose_png(state, ui, Some(name));
        }
    });
    engine.on_click(ids.rename, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.images.table) {
            resource_commands::ask_name(state, ui, NameRequest::Rename(ResourceKind::Images, name));
        }
    });
    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.images.table) {
            resource_commands::confirm_delete(state, ui, ResourceKind::Images, &name);
        }
    });
    engine.on_selection_change(ids.table, |state: &mut ChassisState, ui| {
        app::refresh(ui, state);
    });
    engine.on_activate(ids.table, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.images.table) {
            choose_png(state, ui, Some(name));
        }
    });

    for target in [ids.root, drawer.expander, drawer.list] {
        engine.set_drop_target(target, DropTarget::new().accepts::<Vec<PathBuf>>());
        engine.on_drop(
            target,
            |state: &mut ChassisState, ui, payload: &DragPayload| {
                if let Some(paths) = payload.get::<Vec<PathBuf>>() {
                    import_paths(state, ui, paths);
                }
            },
        );
    }
}

/// Shows or hides the editor, and makes its widgets match the resource file: the table's rows,
/// the buttons that need a selection, and the preview of the selected image.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `editor` - The editor's model.
/// * `file` - The resource file; `None` when no project is open, which hides the editor.
/// * `drawer` - The drawer's selection: an image selected there (after a rename, for example)
///   is selected in the table when the table has no selection.
pub fn show(
    cache: &mut WidgetCache,
    ids: &ImagesEditorIds,
    editor: &ImagesEditor,
    file: Option<&FormFile>,
    drawer: Option<&(ResourceKind, String)>,
) {
    let open = editor.open && file.is_some();

    table::set_hidden(cache, ids.root, !open);

    let Some(file) = file.filter(|_| open) else {
        return;
    };

    table::sync(
        cache,
        ids.table,
        rows(file).iter().map(ImageRow::cells).collect(),
    );

    if let Some((ResourceKind::Images, name)) = drawer
        && table::selected_name(cache, ids.table).is_none()
    {
        table::select(cache, ids.table, name);
    }

    let selected = table::selected_name(cache, ids.table);

    for button in [ids.replace, ids.rename, ids.delete] {
        table::set_enabled(cache, button, selected.is_some());
    }

    let id = selected
        .as_deref()
        .and_then(|name| resources::id_of(file, ResourceKind::Images, name));
    let picture = id.and_then(|id| picture(file, id));
    let caption = match (&selected, &picture) {
        (None, _) => "Select an image to preview it".to_string(),
        (Some(name), None) => format!("{name} has no picture: Replace it with a PNG file"),
        (Some(name), Some((_, size))) => format!("{name}  {}", size_label(Some(*size))),
    };

    page::show_preview(
        cache,
        &ids.preview,
        picture.as_ref().map(|(key, size)| (key.as_str(), *size)),
        &caption,
    );
}

/// Opens the editor in place of the Designer and Code tabs, with an image selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `name` - The image to select; `None` keeps the table's selection.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost, name: Option<&str>) {
    app::close_resource_editors(state);
    state.images.open = true;
    state.message.clear();
    app::refresh(host, state);

    if let Some(name) = name {
        table::select(host.widgets(), state.ids.images.table, name);
        app::refresh(host, state);
    }
}

/// Closes the editor, bringing the Designer and Code tabs back.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close(state: &mut ChassisState) {
    state.images.open = false;
}

/// Asks for a PNG file with the file chooser, then imports it, or gives it to an image.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `replacing` - The image to give the file to; `None` to import it as a new image.
pub fn choose_png(state: &mut ChassisState, ui: &mut Ui<ChassisState>, replacing: Option<String>) {
    if state.resources.is_none() || ui.widgets().top_modal().is_some() {
        return;
    }

    let chooser = ui.file_chooser(
        FileChooserMode::Open,
        state.folder.clone(),
        PNG_FILTER,
        move |state: &mut ChassisState, ui, path| {
            let Some(path) = path else {
                return;
            };

            match &replacing {
                Some(name) => replace_from(state, ui, name, &path),
                None => import_paths(state, ui, std::slice::from_ref(&path)),
            }
        },
    );

    app::float(ui, chooser.id());
}

/// Imports PNG files as new images, as one undoable change, then opens the editor with the last
/// one selected.  Files that are not PNG files are skipped, and the status bar says so.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `paths` - The files.
pub fn import_paths(state: &mut ChassisState, ui: &mut Ui<ChassisState>, paths: &[PathBuf]) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let mut added = Vec::new();
    let mut refused = None;

    for path in paths {
        match import(&mut file, path) {
            Ok(name) => added.push(name),
            Err(error) => refused = refused.or(Some(error)),
        }
    }

    if let Some(last) = added.last().cloned() {
        let description = match added.as_slice() {
            [one] => format!("Import image {one}"),
            many => format!("Import {} images", many.len()),
        };

        resource_commands::push_edit(
            state,
            ui,
            description,
            file,
            Some((ResourceKind::Images, last.clone())),
        );
        open(state, ui, Some(&last));
    }

    if let Some(error) = refused {
        state.message = error.to_string();
        app::refresh_status(ui.widgets(), state);
    }
}

/// Gives an image the picture in a PNG file, as one undoable change.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The image.
/// * `path` - The PNG file.
pub fn replace_from(state: &mut ChassisState, ui: &mut Ui<ChassisState>, name: &str, path: &Path) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let result = read_png(path).and_then(|data| replace(&mut file, name, data));

    match result {
        Ok(()) => {
            resource_commands::push_edit(
                state,
                ui,
                format!("Replace image {name}"),
                file,
                Some((ResourceKind::Images, name.to_string())),
            );
            open(state, ui, Some(name));
        }
        Err(error) => {
            state.message = error.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}
