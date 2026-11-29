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

//! # The icon editor
//!
//! An icon is a picture with a caption, put together from the resource file's images: its
//! **image**, an optional **mask**, an optional **selected** image (drawn while the icon is
//! selected), and a **caption**.  Opening an icon from the project drawer shows the icons in the
//! editor pane, in place of the Designer and Code tabs:
//!
//! ```text
//!   Panel (the page; hidden until an icon is opened)
//!    ├── add      Button      Add      asks for a name; the new icon shows the first image
//!    ├── rename   Button      Rename   asks for a new name
//!    ├── delete   Button      Delete   asks first; warns and keeps an icon that is used
//!    ├── table    TableView   Name | ID | Caption, one row per icon, sortable
//!    └── side     Panel
//!         ├── Image, Mask, Selected   a button each, naming the image; a click picks the next
//!         ├── Caption                 a field; Return keeps the caption
//!         ├── preview                 the image at 1x and 2x, and the caption
//!         └── selected preview        the selected image at 1x and 2x
//! ```
//!
//! Clicking **Image** picks the next image in the resource file; **Mask** and **Selected** also
//! pass through `(none)`.  Every change is one step on the undo stack.  The mask is kept for
//! programs that use it; the preview and the icon widget draw the image and the selected image.
//!
//! ```mermaid
//! flowchart LR
//!     table[Table: Name, ID, Caption] -->|select| side[Image, Mask, Selected, Caption]
//!     side -->|click a part| next[Next image, or none] --> edit[One undoable change]
//!     side -->|Return in Caption| edit
//!     edit --> preview[Preview at 1x and 2x]
//! ```
//!
//! A widget property can refer to an icon ([`FormValue::IconResource`]); the loader gives the
//! widget the icon's image, selected image, and caption.  [`set_icon_ref`] makes such a
//! reference, [`reference_label`] shows one as `@icons.NAME`, and [`widget_users`] lists the
//! widgets that use an icon.

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, FormValue};
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::editors::images;
use crate::editors::page::{
    self, BAR_H, HEADER_H, INSET, MAX_VISIBLE_ROWS, PREVIEW_H, Preview, ROW_H, SIDE_W,
};
use crate::editors::{references, table};
use crate::project::resources::{self, ResourceError, ResourceKind};
use crate::resource_commands::{self, NameRequest};

/// What an icon reference shows before the icon's name: `@icons.SAVE_ICON`.
pub const REFERENCE_PREFIX: &str = "@icons.";

/// What a part with no image shows.
pub const NONE_LABEL: &str = "(none)";

/// The width of the Name column, in pixels.
const NAME_W: u32 = 200;

/// The width of the ID column, in pixels.
const ID_W: u32 = 60;

/// The width of the Caption column, in pixels.
const CAPTION_W: u32 = 200;

/// The width of the labels in the side pane, in pixels.
const LABEL_W: u32 = 72;

/// The distance between the side pane's rows, in pixels.
const ROW_STEP: i32 = BAR_H as i32 + INSET;

/// One of the images an icon is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconPart {
    /// The picture: always one of the images.
    Image,
    /// The mask: an image, or none.
    Mask,
    /// The picture drawn while the icon is selected: an image, or none.
    Selected,
}

impl IconPart {
    /// Every part, in the order the side pane shows them.
    pub const ALL: [IconPart; 3] = [IconPart::Image, IconPart::Mask, IconPart::Selected];

    /// Returns the part's label in the side pane.
    ///
    /// # Returns
    ///
    /// `Image`, `Mask`, or `Selected`.
    pub fn title(self) -> &'static str {
        match self {
            IconPart::Image => "Image",
            IconPart::Mask => "Mask",
            IconPart::Selected => "Selected",
        }
    }

    /// Returns whether the part may have no image.
    ///
    /// # Returns
    ///
    /// `false` for the image, `true` for the mask and the selected image.
    pub fn optional(self) -> bool {
        self != IconPart::Image
    }
}

/// One icon, as a row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRow {
    /// The icon's ID, assigned once and never reused.
    pub id: u32,
    /// The icon's name, an identifier such as `SAVE_ICON`.
    pub name: String,
    /// The icon's caption.
    pub caption: String,
}

impl IconRow {
    /// Returns the row's cells, in column order.
    ///
    /// # Returns
    ///
    /// The name, the ID, and the caption.
    pub fn cells(&self) -> Vec<String> {
        vec![self.name.clone(), self.id.to_string(), self.caption.clone()]
    }
}

/// Returns the icons to show, in ID order.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// One row per icon.
pub fn rows(file: &FormFile) -> Vec<IconRow> {
    let mut rows: Vec<IconRow> = file
        .resources
        .icons
        .iter()
        .map(|e| IconRow {
            id: e.id,
            name: e.name.clone(),
            caption: e.value.caption.clone(),
        })
        .collect();

    rows.sort_by_key(|row| row.id);
    rows
}

/// Returns the ID of an icon, or why there is none.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
///
/// # Returns
///
/// The ID.
///
/// # Errors
///
/// A [`ResourceError`] if there is no icon with that name.
fn icon_id(file: &FormFile, name: &str) -> Result<u32, ResourceError> {
    resources::id_of(file, ResourceKind::Icons, name)
        .ok_or_else(|| ResourceError(format!("There is no icon named {name}")))
}

/// Returns the image an icon uses for a part.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
/// * `part` - The part.
///
/// # Returns
///
/// The image's ID, or `None` if there is no such icon or the part has no image.
pub fn part(file: &FormFile, name: &str, part: IconPart) -> Option<u32> {
    let icon = &file.resources.icons.by_name(name)?.value;

    match part {
        IconPart::Image => Some(icon.image),
        IconPart::Mask => icon.mask,
        IconPart::Selected => icon.selected,
    }
}

/// Sets the image an icon uses for a part.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
/// * `part` - The part.
/// * `image` - The image's ID; `None` for no image (the mask and selected image only).
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such icon or image, or `image` is `None` for the icon's
/// image.
pub fn set_part(
    file: &mut FormFile,
    name: &str,
    part: IconPart,
    image: Option<u32>,
) -> Result<(), ResourceError> {
    let id = icon_id(file, name)?;

    if let Some(image) = image
        && file.resources.images.get(image).is_none()
    {
        return Err(ResourceError(format!("There is no image {image}")));
    }

    let Some(icon) = file.resources.icons.get_mut(id) else {
        return Err(ResourceError(format!("There is no icon named {name}")));
    };

    match (part, image) {
        (IconPart::Image, Some(image)) => icon.image = image,
        (IconPart::Image, None) => {
            return Err(ResourceError("An icon always shows an image".to_string()));
        }
        (IconPart::Mask, image) => icon.mask = image,
        (IconPart::Selected, image) => icon.selected = image,
    }

    Ok(())
}

/// Returns the image after another, in the resource file's order: what a click on a part picks.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `current` - The image the part shows now; `None` for none.
/// * `optional` - The part may have no image, so `(none)` comes after the last image.
///
/// # Returns
///
/// The next image's ID, or `None` for none.  After the last image comes the first (or none,
/// for an optional part); with no images, `None`.
pub fn next_image(file: &FormFile, current: Option<u32>, optional: bool) -> Option<u32> {
    let ids: Vec<u32> = file.resources.images.iter().map(|e| e.id).collect();
    let after = current
        .and_then(|id| ids.iter().position(|&i| i == id))
        .map_or(0, |at| at + 1);

    match ids.get(after) {
        Some(&id) => Some(id),
        None if optional && current.is_some() => None,
        None => ids.first().copied(),
    }
}

/// Moves a part on to the next image ([`next_image`]).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
/// * `which` - The part.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such icon, or no image for its picture.
pub fn cycle_part(file: &mut FormFile, name: &str, which: IconPart) -> Result<(), ResourceError> {
    icon_id(file, name)?;

    let next = next_image(file, part(file, name, which), which.optional());

    set_part(file, name, which, next)
}

/// Changes an icon's caption.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
/// * `caption` - The new caption.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no icon with that name.
pub fn set_caption(file: &mut FormFile, name: &str, caption: &str) -> Result<(), ResourceError> {
    let id = icon_id(file, name)?;

    if let Some(icon) = file.resources.icons.get_mut(id) {
        icon.caption = caption.to_string();
    }

    Ok(())
}

/// Returns what a part's button shows: the image's name, or [`NONE_LABEL`].
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `image` - The image's ID, or `None`.
///
/// # Returns
///
/// The label.
pub fn choice_label(file: &FormFile, image: Option<u32>) -> String {
    image
        .and_then(|id| file.resources.images.get(id))
        .map_or_else(|| NONE_LABEL.to_string(), |e| e.name.clone())
}

/// Returns how a reference to an icon is shown, such as in the inspector.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `id` - The icon's ID.
///
/// # Returns
///
/// `@icons.NAME`, or `None` if no icon has that ID.
pub fn reference_label(file: &FormFile, id: u32) -> Option<String> {
    file.resources
        .icons
        .get(id)
        .map(|e| format!("{REFERENCE_PREFIX}{}", e.name))
}

/// Makes a widget's property refer to an icon: the widget shows the icon's image, selected
/// image, and caption, and follows them when they change.  Any earlier value is replaced.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
/// * `property` - The property's name, such as `path`.
/// * `name` - The icon's name.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such widget or icon.
pub fn set_icon_ref(
    file: &mut FormFile,
    object: u32,
    property: &str,
    name: &str,
) -> Result<(), ResourceError> {
    let id = icon_id(file, name)?;

    references::set_property(file, object, property, FormValue::IconResource(id))
}

/// Returns the widgets whose properties refer to an icon.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name.
///
/// # Returns
///
/// One description per property that refers to it, such as `widget SAVE (path)`.  Empty when
/// no widget uses it.
pub fn widget_users(file: &FormFile, name: &str) -> Vec<String> {
    let Some(id) = resources::id_of(file, ResourceKind::Icons, name) else {
        return Vec::new();
    };

    references::widgets_using(file, |value| *value == FormValue::IconResource(id))
}

/// The editor's model: whether it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IconsEditor {
    /// The editor is shown in place of the Designer and Code tabs.
    pub open: bool,
}

/// The IDs of the editor's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconsEditorIds {
    /// The page, a child of the editor pane.
    pub root: WidgetId,
    /// The Add button.
    pub add: WidgetId,
    /// The Rename button.
    pub rename: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The table of icons.
    pub table: WidgetId,
    /// The side pane.
    pub side: WidgetId,
    /// The Image, Mask, and Selected buttons, in [`IconPart::ALL`] order.
    pub parts: [WidgetId; 3],
    /// The caption field.
    pub caption: WidgetId,
    /// The preview of the icon's image and caption.
    pub preview: Preview,
    /// The preview of the selected image.
    pub selected_preview: Preview,
}

impl IconsEditorIds {
    /// Returns the button of a part.
    ///
    /// # Arguments
    ///
    /// * `part` - The part.
    ///
    /// # Returns
    ///
    /// The button's ID.
    pub fn part(&self, part: IconPart) -> WidgetId {
        self.parts[part as usize]
    }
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
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> IconsEditorIds {
    let (root, buttons) = page::build_page(engine, pane, &["Add", "Rename", "Delete"]);
    let table = TableView::new(VecTable::new(Vec::<[String; 3]>::new()))
        .row_height(ROW_H)
        .header_height(HEADER_H)
        .max_visible_rows(MAX_VISIBLE_ROWS)
        .column(TableColumn::new("Name", NAME_W))
        .column(TableColumn::new("ID", ID_W).align(TextJustify::Right))
        .column(TableColumn::new("Caption", CAPTION_W));
    let table = engine.add_child_widget(root, table);
    let side = page::build_side(engine, root);
    let field_x = LABEL_W as i32 + INSET;
    let field_w = SIDE_W - field_x as u32;
    let label = |text: &str, y: i32| {
        Text::new(text)
            .size(LABEL_W, BAR_H)
            .at(0, y)
            .justify(TextJustify::Left)
    };
    let mut parts = [side; 3];

    for (row, part) in IconPart::ALL.into_iter().enumerate() {
        let y = row as i32 * ROW_STEP;

        engine.add_child_widget(side, label(part.title(), y));
        parts[row] = engine.add_child_widget(
            side,
            Button::new(NONE_LABEL)
                .without_mnemonic()
                .size(field_w, BAR_H)
                .at(field_x, y),
        );
    }

    let caption_y = 3 * ROW_STEP;

    engine.add_child_widget(side, label("Caption", caption_y));

    let caption = engine.add_child_widget(
        side,
        TextField::new()
            .placeholder("Caption")
            .size(field_w, BAR_H)
            .at(field_x, caption_y),
    );
    let preview_top = caption_y + ROW_STEP + INSET;
    let preview = page::build_preview(engine, side, preview_top);
    let selected_preview =
        page::build_preview(engine, side, preview_top + PREVIEW_H as i32 + INSET);

    IconsEditorIds {
        root,
        add: buttons[0],
        rename: buttons[1],
        delete: buttons[2],
        table,
        side,
        parts,
        caption,
        preview,
        selected_preview,
    }
}

/// Connects the editor's widgets to the application: the buttons, the table, the parts, and
/// the caption field.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The editor's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: IconsEditorIds) {
    engine.on_click(ids.add, |state: &mut ChassisState, ui| {
        resource_commands::ask_name(state, ui, NameRequest::Add(ResourceKind::Icons));
    });
    engine.on_click(ids.rename, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.icons.table) {
            resource_commands::ask_name(state, ui, NameRequest::Rename(ResourceKind::Icons, name));
        }
    });
    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        if let Some(name) = table::selected_name(ui.widgets(), state.ids.icons.table) {
            resource_commands::confirm_delete(state, ui, ResourceKind::Icons, &name);
        }
    });
    engine.on_selection_change(ids.table, |state: &mut ChassisState, ui| {
        app::refresh(ui, state);
    });

    for which in IconPart::ALL {
        engine.on_click(ids.part(which), move |state: &mut ChassisState, ui| {
            edit(state, ui, |file, name| {
                cycle_part(file, name, which)
                    .map(|()| format!("Change the {} of icon {name}", which.title().to_lowercase()))
            });
        });
    }

    engine.on_editing_finished(ids.caption, |state: &mut ChassisState, ui| {
        let typed = ui
            .widgets()
            .get_as::<TextField>(state.ids.icons.caption)
            .map(TextField::text)
            .unwrap_or_default();

        edit(state, ui, |file, name| {
            set_caption(file, name, &typed).map(|()| format!("Edit caption of icon {name}"))
        });
    });
}

/// Changes the selected icon, as one undoable change if anything changed.  A refused change
/// says why in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `change` - Changes the resource file's icon by name, returning the change's description.
fn edit(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    change: impl FnOnce(&mut FormFile, &str) -> Result<String, ResourceError>,
) {
    let Some(name) = table::selected_name(ui.widgets(), state.ids.icons.table) else {
        return;
    };
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match change(&mut file, &name) {
        Ok(description) => {
            if Some(&file) != state.resources.as_ref() {
                resource_commands::push_edit(
                    state,
                    ui,
                    description,
                    file,
                    Some((ResourceKind::Icons, name.clone())),
                );
            }

            table::select(ui.widgets(), state.ids.icons.table, &name);
            app::refresh(ui, state);
        }
        Err(error) => {
            state.message = error.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Shows or hides the editor, and makes its widgets match the resource file: the table's rows,
/// the buttons that need a selection, and the selected icon's parts, caption, and previews.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `editor` - The editor's model.
/// * `file` - The resource file; `None` when no project is open, which hides the editor.
/// * `drawer` - The drawer's selection: an icon selected there is selected in the table when
///   the table has no selection.
pub fn show(
    cache: &mut WidgetCache,
    ids: &IconsEditorIds,
    editor: &IconsEditor,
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
        rows(file).iter().map(IconRow::cells).collect(),
    );

    if let Some((ResourceKind::Icons, name)) = drawer
        && table::selected_name(cache, ids.table).is_none()
    {
        table::select(cache, ids.table, name);
    }

    let selected = table::selected_name(cache, ids.table);
    let icon = selected
        .as_deref()
        .and_then(|name| file.resources.icons.by_name(name));

    for button in [ids.rename, ids.delete, ids.caption]
        .into_iter()
        .chain(ids.parts)
    {
        table::set_enabled(cache, button, icon.is_some());
    }

    for which in IconPart::ALL {
        let label = selected.as_deref().map_or_else(String::new, |name| {
            choice_label(file, part(file, name, which))
        });

        if let Some(button) = cache.get_as_mut::<Button>(ids.part(which))
            && button.get_text() != label
        {
            button.set_text(label);
        }
    }

    let caption = icon.map(|e| e.value.caption.clone()).unwrap_or_default();

    if cache.focused() != Some(ids.caption)
        && let Some(field) = cache.get_as_mut::<TextField>(ids.caption)
        && field.text() != caption
    {
        field.set_text(&caption);
    }

    let normal = icon.and_then(|e| images::picture(file, e.value.image));
    let selected_picture = icon
        .and_then(|e| e.value.selected)
        .and_then(|id| images::picture(file, id));
    let normal_caption = match (icon, &normal) {
        (None, _) => "Select an icon to preview it".to_string(),
        (Some(e), None) => format!("{} has no picture", choice_label(file, Some(e.value.image))),
        (Some(e), Some(_)) => e.value.caption.clone(),
    };
    let selected_caption = match (icon, &selected_picture) {
        (None, _) => String::new(),
        (Some(_), None) => "No selected image".to_string(),
        (Some(e), Some(_)) => format!("Selected: {}", choice_label(file, e.value.selected)),
    };

    page::show_preview(
        cache,
        &ids.preview,
        normal.as_ref().map(|(key, size)| (key.as_str(), *size)),
        &normal_caption,
    );
    page::show_preview(
        cache,
        &ids.selected_preview,
        selected_picture
            .as_ref()
            .map(|(key, size)| (key.as_str(), *size)),
        &selected_caption,
    );
}

/// Opens the editor in place of the Designer and Code tabs, with an icon selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `name` - The icon to select; `None` keeps the table's selection.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost, name: Option<&str>) {
    app::close_resource_editors(state);
    state.icons.open = true;
    state.message.clear();
    app::refresh(host, state);

    if let Some(name) = name {
        table::select(host.widgets(), state.ids.icons.table, name);
        app::refresh(host, state);
    }
}

/// Closes the editor, bringing the Designer and Code tabs back.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close(state: &mut ChassisState) {
    state.icons.open = false;
}
