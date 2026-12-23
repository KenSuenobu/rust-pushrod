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

//! # The file editor
//!
//! Applications ship data besides pictures and text (a license, a template, a table of rates);
//! keeping it in the resource file keeps the application a single binary.  Opening a file from
//! the project drawer shows the resource file's files in the editor pane, in place of the
//! Designer and Code tabs:
//!
//! ```text
//!   Panel (the page; hidden until a file is opened)
//!    ├── add      Button      Add      imports files chosen in the file chooser
//!    ├── replace  Button      Replace  gives the selected file new contents; its ID stays
//!    ├── rename   Button      Rename   asks for a new name
//!    ├── export   Button      Export   writes the selected file's contents to disk
//!    ├── delete   Button      Delete   asks first
//!    ├── table    TableView   Name | ID | Type | Size, one row per file, sortable
//!    └── side     Panel       the selected file's type and size, and a preview of a text file
//! ```
//!
//! Files dropped from the operating system onto the page, or onto the drawer's **Files**
//! section, are imported too: each becomes a file named after its file name (`LICENSE.txt` is
//! `LICENSE`), with a MIME type from its extension ([`mime_for`]).  Every import, replacement,
//! rename, and deletion is one step on the undo stack.
//!
//! ```mermaid
//! flowchart LR
//!     drop[Files dropped on Files] --> import[Import: name and type from the file]
//!     add[Add: file chooser] --> import
//!     import --> table[Table: Name, ID, Type, Size]
//!     table -->|select| side[Type, size, and text preview]
//!     table -->|Replace or double-click| chooser[File chooser] --> replace[New contents, same ID]
//!     table -->|Export| save[Save chooser] --> disk[Contents written to disk]
//!     table -->|Delete| confirm[Delete or Cancel]
//! ```
//!
//! At run time the application loads a file by its generated ID:
//! `resources.file(ids::files::LICENSE)` returns its bytes.

use std::path::{Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::font::Font;
use pushrod::form::{FileResource, FormFile};
use pushrod::geometry::{Rect, Size, point};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Wrap};
use pushrod::widget::WidgetId;
use pushrod_widgets::custom_paint::CustomPaint;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::editors::page::{
    self, BACKDROP_COLOR, BAR_H, HEADER_H, INSET, LABEL_H, MAX_VISIBLE_ROWS, ROW_H, SIDE_W,
};
use crate::editors::{import, table};
use crate::project::resources::{self, ResourceError, ResourceKind};
use crate::project_drawer::Section;
use crate::resource_commands::{self, NameRequest};

/// The name given to a file whose file name has no letters or digits.
pub const DEFAULT_NAME: &str = "FILE";

/// The type of a file whose extension is not in [`MIME_TYPES`].
pub const DEFAULT_MIME: &str = "application/octet-stream";

/// The most characters of a text file the preview shows.
pub const PREVIEW_CHARS: usize = 4000;

/// File extensions (in lower case) and the MIME types they are given.
pub const MIME_TYPES: [(&str, &str); 24] = [
    ("txt", "text/plain"),
    ("md", "text/markdown"),
    ("csv", "text/csv"),
    ("tsv", "text/tab-separated-values"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("css", "text/css"),
    ("js", "text/javascript"),
    ("json", "application/json"),
    ("toml", "application/toml"),
    ("xml", "application/xml"),
    ("yaml", "application/yaml"),
    ("yml", "application/yaml"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("pdf", "application/pdf"),
    ("zip", "application/zip"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("wav", "audio/wav"),
    ("mp3", "audio/mpeg"),
];

/// The width of the Name column, in pixels.
const NAME_W: u32 = 110;

/// The width of the ID column, in pixels.
const ID_W: u32 = 36;

/// The width of the Type column, in pixels.
const TYPE_W: u32 = 110;

/// The width of the Size column, in pixels.
const SIZE_W: u32 = 76;

/// The width of the labels in the side pane, in pixels.
const LABEL_W: u32 = 72;

/// The height of the text preview, in pixels.
const PREVIEW_TEXT_H: u32 = 420;

/// The space between the preview's backdrop and its text, in pixels.
const PREVIEW_MARGIN: u32 = 6;

/// One file, as a row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    /// The file's ID, assigned once and never reused.
    pub id: u32,
    /// The file's name, an identifier such as `LICENSE`.
    pub name: String,
    /// The file's MIME type, such as `text/plain`.
    pub mime: String,
    /// The file's size in bytes.
    pub size: usize,
}

impl FileRow {
    /// Returns the row's cells, in column order.
    ///
    /// # Returns
    ///
    /// The name, the ID, the type, and the size ([`size_label`]).
    pub fn cells(&self) -> Vec<String> {
        vec![
            self.name.clone(),
            self.id.to_string(),
            self.mime.clone(),
            size_label(self.size),
        ]
    }
}

/// Returns the files to show, in ID order.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// One row per file.
pub fn rows(file: &FormFile) -> Vec<FileRow> {
    let mut rows: Vec<FileRow> = file
        .resources
        .files
        .iter()
        .map(|e| FileRow {
            id: e.id,
            name: e.name.clone(),
            mime: e.value.mime.clone(),
            size: e.value.data.len(),
        })
        .collect();

    rows.sort_by_key(|row| row.id);
    rows
}

/// Returns how a size is shown: `512 bytes`, `1 byte`, `2.0 KB`, or `3.5 MB` (a kilobyte is
/// 1024 bytes).
///
/// # Arguments
///
/// * `bytes` - The size in bytes.
///
/// # Returns
///
/// The label.
pub fn size_label(bytes: usize) -> String {
    const KB: f64 = 1024.0;

    match bytes {
        1 => "1 byte".to_string(),
        0..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / KB),
        _ => format!("{:.1} MB", bytes as f64 / (KB * KB)),
    }
}

/// Returns the MIME type a file is given, from its extension ([`MIME_TYPES`]).
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The type, such as `text/plain`; [`DEFAULT_MIME`] for an unknown or missing extension.
pub fn mime_for(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    MIME_TYPES
        .iter()
        .find(|(ext, _)| *ext == extension)
        .map_or(DEFAULT_MIME, |(_, mime)| mime)
}

/// Returns the extension a file of a type is exported with.
///
/// # Arguments
///
/// * `mime` - The MIME type.
///
/// # Returns
///
/// The first extension [`MIME_TYPES`] gives the type, or `None` for an unknown type.
pub fn extension_for(mime: &str) -> Option<&'static str> {
    MIME_TYPES
        .iter()
        .find(|(_, m)| *m == mime)
        .map(|(ext, _)| *ext)
}

/// Returns whether a type is text: `text/*`, JSON, TOML, XML, YAML, or SVG.
///
/// # Arguments
///
/// * `mime` - The MIME type.
///
/// # Returns
///
/// `true` for a text type.
pub fn is_text_type(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json"
                | "application/toml"
                | "application/xml"
                | "application/yaml"
                | "image/svg+xml"
        )
}

/// Returns the text a file's preview shows: a text type, or an untyped file, whose bytes are
/// UTF-8 without NUL characters, cut to [`PREVIEW_CHARS`] characters.
///
/// # Arguments
///
/// * `value` - The file.
///
/// # Returns
///
/// The text, or `None` when the file is not text.
pub fn preview_text(value: &FileResource) -> Option<String> {
    if !is_text_type(&value.mime) && value.mime != DEFAULT_MIME {
        return None;
    }

    let text = std::str::from_utf8(&value.data).ok()?;

    if text.contains('\0') {
        return None;
    }

    Some(text.chars().take(PREVIEW_CHARS).collect())
}

/// Returns the name a file is exported under: its resource name with the extension of its
/// type, such as `LICENSE.txt`.
///
/// # Arguments
///
/// * `name` - The file's resource name.
/// * `mime` - Its MIME type.
///
/// # Returns
///
/// The file name.
pub fn export_name(name: &str, mime: &str) -> String {
    match extension_for(mime) {
        Some(ext) => format!("{name}.{ext}"),
        None => name.to_string(),
    }
}

/// Adds bytes as a new file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `base` - The name wanted; a number is added if another file has it.
/// * `mime` - The MIME type.
/// * `data` - The bytes, stored untouched.
///
/// # Returns
///
/// The new file's name.
///
/// # Errors
///
/// A [`ResourceError`] if the file table cannot take another file.
pub fn import_bytes(
    file: &mut FormFile,
    base: &str,
    mime: &str,
    data: Vec<u8>,
) -> Result<String, ResourceError> {
    let name = import::unused_name(file, ResourceKind::Files, base);

    file.resources
        .files
        .add(&name, FileResource::new(mime.to_string(), data))
        .map_err(|e| ResourceError(e.to_string()))?;
    Ok(name)
}

/// Imports a file from disk, named after it, with a type from its extension.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `path` - The file on disk.
///
/// # Returns
///
/// The new file's name.
///
/// # Errors
///
/// A [`ResourceError`] if the file cannot be read.
pub fn import(file: &mut FormFile, path: &Path) -> Result<String, ResourceError> {
    let data = import::read(path)?;

    import_bytes(
        file,
        &import::name_from_path(path, DEFAULT_NAME),
        mime_for(path),
        data,
    )
}

/// Gives a file new contents and type.  Its name and ID stay the same, so code that loads it by
/// ID gets the new contents.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The file's name.
/// * `mime` - The new MIME type.
/// * `data` - The new contents.
///
/// # Returns
///
/// `Ok(())` once replaced.
///
/// # Errors
///
/// A [`ResourceError`] if there is no file with that name.
pub fn replace(
    file: &mut FormFile,
    name: &str,
    mime: &str,
    data: Vec<u8>,
) -> Result<(), ResourceError> {
    let id = resources::id_of(file, ResourceKind::Files, name)
        .ok_or_else(|| ResourceError(format!("There is no file named {name}")))?;

    if let Some(value) = file.resources.files.get_mut(id) {
        value.mime = mime.to_string();
        value.data = data;
    }

    Ok(())
}

/// Writes a file's contents to disk.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The file's name.
/// * `path` - Where to write it; an existing file is overwritten.
///
/// # Returns
///
/// `Ok(())` once written.
///
/// # Errors
///
/// A [`ResourceError`] if there is no file with that name or it cannot be written.
pub fn export(file: &FormFile, name: &str, path: &Path) -> Result<(), ResourceError> {
    let entry = file
        .resources
        .files
        .by_name(name)
        .ok_or_else(|| ResourceError(format!("There is no file named {name}")))?;

    // storage-check: allow (the file goes where the user chose, outside the project)
    std::fs::write(path, &entry.value.data)
        .map_err(|e| ResourceError(format!("{}: {e}", import::shown_name(path))))
}

/// The editor's model: whether it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesEditor {
    /// The editor is shown in place of the Designer and Code tabs.
    pub open: bool,
}

/// The IDs of the editor's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilesEditorIds {
    /// The page, a child of the editor pane.
    pub root: WidgetId,
    /// The Add button.
    pub add: WidgetId,
    /// The Replace button.
    pub replace: WidgetId,
    /// The Rename button.
    pub rename: WidgetId,
    /// The Export button.
    pub export: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The table of files.
    pub table: WidgetId,
    /// The side pane.
    pub side: WidgetId,
    /// The selected file's type.
    pub mime: WidgetId,
    /// The selected file's size.
    pub size: WidgetId,
    /// The text preview, or why there is none: a `CustomPaint<String>` holding the text.
    pub preview: WidgetId,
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
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> FilesEditorIds {
    let (root, buttons) = page::build_page(
        engine,
        pane,
        &["Add", "Replace", "Rename", "Export", "Delete"],
    );
    let table = TableView::new(VecTable::new(Vec::<[String; 4]>::new()))
        .row_height(ROW_H)
        .header_height(HEADER_H)
        .max_visible_rows(MAX_VISIBLE_ROWS)
        .column(TableColumn::new("Name", NAME_W))
        .column(TableColumn::new("ID", ID_W).align(TextJustify::Right))
        .column(TableColumn::new("Type", TYPE_W))
        .column(TableColumn::new("Size", SIZE_W).align(TextJustify::Right));
    let table = engine.add_child_widget(root, table);
    let side = page::build_side(engine, root);
    let value_x = LABEL_W as i32 + INSET;
    let value_w = SIDE_W - value_x as u32;
    let text = |msg: &str, x: i32, y: i32, w: u32| {
        Text::new(msg)
            .size(w, BAR_H)
            .at(x, y)
            .justify(TextJustify::Left)
    };
    let step = BAR_H as i32;

    engine.add_child_widget(side, text("Type", 0, 0, LABEL_W));

    let mime = engine.add_child_widget(side, text("", value_x, 0, value_w));

    engine.add_child_widget(side, text("Size", 0, step, LABEL_W));

    let size = engine.add_child_widget(side, text("", value_x, step, value_w));

    engine.add_child_widget(side, text("Preview", 0, 2 * step + INSET, LABEL_W));

    let preview = CustomPaint::with_data(
        point(0, 2 * step + INSET + LABEL_H as i32 + INSET),
        Size::new(SIDE_W, PREVIEW_TEXT_H),
        String::new(),
        |p, area, msg: &String| paint_preview(p, area, msg),
    );
    let preview = engine.add_child_widget(side, preview);

    FilesEditorIds {
        root,
        add: buttons[0],
        replace: buttons[1],
        rename: buttons[2],
        export: buttons[3],
        delete: buttons[4],
        table,
        side,
        mime,
        size,
        preview,
    }
}

/// Connects the editor's widgets to the application: the buttons, the table, and files dropped
/// on the page or on the drawer's Files section.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The editor's widgets.
/// * `drawer` - The drawer's Files section, which also takes dropped files.
pub fn connect(engine: &mut Engine<ChassisState>, ids: FilesEditorIds, drawer: Section) {
    engine.on_click(ids.add, |state: &mut ChassisState, ui| {
        choose_file(state, ui, None);
    });
    engine.on_click(ids.replace, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.files.table) {
            choose_file(state, ui, Some(name));
        }
    });
    engine.on_click(ids.rename, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.files.table) {
            resource_commands::ask_name(state, ui, NameRequest::Rename(ResourceKind::Files, name));
        }
    });
    engine.on_click(ids.export, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.files.table) {
            choose_export(state, ui, name);
        }
    });
    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.files.table) {
            resource_commands::confirm_delete(state, ui, ResourceKind::Files, &name);
        }
    });
    engine.on_selection_change(ids.table, |state: &mut ChassisState, ui| {
        app::refresh(ui, state);
    });
    engine.on_activate(ids.table, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.files.table) {
            choose_file(state, ui, Some(name));
        }
    });
    import::accept_drops(
        engine,
        &[ids.root, drawer.expander, drawer.list],
        import_paths,
    );
}

/// Sets a text widget's text, only if that changes it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text widget.
/// * `msg` - The text.
fn set_text(cache: &mut WidgetCache, id: WidgetId, msg: &str) {
    if let Some(text) = cache.get_as_mut::<Text>(id)
        && text.get_text() != msg
    {
        text.set_text(msg.to_string());
    }
}

/// Shows or hides the editor, and makes its widgets match the resource file: the table's rows,
/// the buttons that need a selection, and the selected file's type, size, and preview.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `editor` - The editor's model.
/// * `file` - The resource file; `None` when no project is open, which hides the editor.
/// * `drawer` - The drawer's selection: a file selected there (after a rename, for example) is
///   selected in the table when the table has no selection.
pub fn show(
    cache: &mut WidgetCache,
    ids: &FilesEditorIds,
    editor: &FilesEditor,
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
        rows(file).iter().map(FileRow::cells).collect(),
    );

    if let Some((ResourceKind::Files, name)) = drawer
        && table::selected_name(cache, ids.table).is_none()
    {
        table::select(cache, ids.table, name);
    }

    let entry =
        table::selected_name(cache, ids.table).and_then(|name| file.resources.files.by_name(&name));

    for button in [ids.replace, ids.rename, ids.export, ids.delete] {
        table::set_enabled(cache, button, entry.is_some());
    }

    let (mime, size, preview) = match entry {
        None => (
            String::new(),
            String::new(),
            "Select a file to preview it".to_string(),
        ),
        Some(e) => (
            e.value.mime.clone(),
            size_label(e.value.data.len()),
            preview_text(&e.value)
                .unwrap_or_else(|| format!("No preview: {} is not text", e.value.mime)),
        ),
    };

    set_text(cache, ids.mime, &mime);
    set_text(cache, ids.size, &size);

    if let Some(widget) = cache.get_as_mut::<CustomPaint<String>>(ids.preview)
        && *widget.data() != preview
    {
        widget.set_data(preview);
    }
}

/// Draws the preview: the text wrapped at spaces, from the top of a flat backdrop.  Text taller
/// than the preview is cut off at its bottom.
///
/// # Arguments
///
/// * `p` - The painter, targeting the preview.
/// * `area` - The preview's size.
/// * `msg` - The text.
fn paint_preview(p: &mut dyn Painter, area: Size, msg: &str) {
    let style = TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left);
    let margin = PREVIEW_MARGIN;
    let width = area.w.saturating_sub(2 * margin);
    let room = area.h.saturating_sub(2 * margin);
    // A block shorter than its rectangle is centered in it, so the rectangle is cut to the block.
    let height = paint::height_for_width(p, &style, msg, width, Wrap::Word, None).min(room);

    paint::fill(p, BACKDROP_COLOR);
    paint::paragraph(
        p,
        Rect::new(margin as i32, margin as i32, width, height),
        &style,
        Color::BLACK,
        msg,
        Wrap::Word,
        None,
    );
}

/// Opens the editor in place of the Designer and Code tabs, with a file selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `name` - The file to select; `None` keeps the table's selection.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost, name: Option<&str>) {
    app::close_resource_editors(state);
    state.files.open = true;
    state.message.clear();
    app::refresh(host, state);

    if let Some(name) = name {
        table::select(host.widgets(), state.ids.files.table, name);
        app::refresh(host, state);
    }
}

/// Closes the editor, bringing the Designer and Code tabs back.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close(state: &mut ChassisState) {
    state.files.open = false;
}

/// Asks for a file with the file chooser, then imports it, or gives its contents to a file.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `replacing` - The file to give the contents to; `None` to import it as a new file.
pub fn choose_file(state: &mut ChassisState, ui: &mut Ui<ChassisState>, replacing: Option<String>) {
    if state.resources.is_none() || ui.widgets().top_modal().is_some() {
        return;
    }

    let chooser = ui.file_chooser(
        FileChooserMode::Open,
        state.folder.clone(),
        "",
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

/// Asks where to export a file with the file chooser, named [`export_name`], then writes it
/// there.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The file.
pub fn choose_export(state: &mut ChassisState, ui: &mut Ui<ChassisState>, name: String) {
    let Some(entry) = state
        .resources
        .as_ref()
        .and_then(|file| file.resources.files.by_name(&name))
    else {
        return;
    };

    if ui.widgets().top_modal().is_some() {
        return;
    }

    let suggested = export_name(&name, &entry.value.mime);
    let chooser = ui.file_chooser(
        FileChooserMode::Save,
        state.folder.clone(),
        "",
        move |state: &mut ChassisState, ui, path| {
            if let Some(path) = path {
                export_to(state, ui, &name, &path);
            }
        },
    );

    if let Some(field) = ui.widgets().get_as_mut::<TextField>(chooser.parts().name) {
        field.set_text(&suggested);
    }

    app::float(ui, chooser.id());
}

/// Writes a file to disk and says so in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The file.
/// * `path` - Where to write it.
pub fn export_to(state: &mut ChassisState, ui: &mut Ui<ChassisState>, name: &str, path: &Path) {
    let Some(file) = state.resources.as_ref() else {
        return;
    };

    state.message = match export(file, name, path) {
        Ok(()) => format!("Exported {name} to {}", path.display()),
        Err(error) => error.to_string(),
    };
    app::refresh_status(ui.widgets(), state);
}

/// Imports files as new files, as one undoable change, then opens the editor with the last one
/// selected.  A file that cannot be read is skipped, and the status bar says so.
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
            [one] => format!("Import file {one}"),
            many => format!("Import {} files", many.len()),
        };

        resource_commands::push_edit(
            state,
            ui,
            description,
            file,
            Some((ResourceKind::Files, last.clone())),
        );
        open(state, ui, Some(&last));
    }

    if let Some(error) = refused {
        state.message = error.to_string();
        app::refresh_status(ui.widgets(), state);
    }
}

/// Gives a file the contents (and type) of a file on disk, as one undoable change.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The file.
/// * `path` - The file on disk.
pub fn replace_from(state: &mut ChassisState, ui: &mut Ui<ChassisState>, name: &str, path: &Path) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let result = import::read(path).and_then(|data| replace(&mut file, name, mime_for(path), data));

    match result {
        Ok(()) => {
            resource_commands::push_edit(
                state,
                ui,
                format!("Replace file {name}"),
                file,
                Some((ResourceKind::Files, name.to_string())),
            );
            open(state, ui, Some(name));
        }
        Err(error) => {
            state.message = error.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}
