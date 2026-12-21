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

//! # The icon picker
//!
//! Every icon property in the inspector opens this modal dialog (mockup
//! `docs/mockups/chassis-icon-picker-1.png`): a searchable grid of icons, each named by its
//! tooltip.
//!
//! ```text
//!   Panel (hidden until opened)
//!    ├── title      Text        "Choose an icon for SaveButton"
//!    ├── search     TextField   narrows the grid by name
//!    ├── cells      ImageButton 8 × 5, one icon each
//!    ├── empty      Text        "No icon matches"
//!    └── None   <   1 / 2   >   Cancel
//! ```
//!
//! The grid lists the project's image lists, then the bundled [`pushrod_icons`] set, then the
//! resource file's images and icons.  A bundled icon that is chosen is added to the project's
//! [`LIST_NAME`] image list (made if there is none), so the project carries only the icons it
//! uses.  The property then holds `icon:NAME`, and the change is one step for **Undo**.
//!
//! ```mermaid
//! flowchart LR
//!     click[Icon property clicked] --> open[open: choices of the file]
//!     open --> search[Search and pages]
//!     search -->|bundled icon| add[add_bundled: images and image list]
//!     search -->|list icon, image, or None| edit
//!     add --> edit[InspectorEdit: one undo step]
//!     edit --> surface[Design surface shows the icon]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, ImageListIcon, ImageListResource, loader};
use pushrod::geometry::{Size, point};
use pushrod::properties::{Property, PropertyKind};
use pushrod::registry::PropertyValue;
use pushrod::resource::{ImageList, icon};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::button::Button;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::editors::{icons, images};
use crate::inspector::grid::InspectorEdit;
use crate::name_prompt::add_behavior;
use crate::resource_commands;

/// The image list the bundled icons chosen are added to.
pub const LIST_NAME: &str = "ICONS";

/// The logical size of the bundled icons added to a project, in pixels.
pub const ICON_SIZE: u32 = 16;

/// How many icons a row of the grid holds.
pub const COLUMNS: usize = 8;

/// How many icons a page of the grid holds: five rows.
pub const PAGE: usize = COLUMNS * 5;

/// The dialog's width, in pixels.
pub const PICKER_W: u32 = 384;

/// The dialog's height, in pixels.
pub const PICKER_H: u32 = 352;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width and height of a cell, in pixels.
const CELL: u32 = 40;

/// The distance from one cell to the next, in pixels.
const PITCH: i32 = 44;

/// The top of the grid, in pixels.
const GRID_Y: i32 = 76;

/// The top of the buttons under the grid, in pixels.
const BUTTONS_Y: i32 = 308;

/// The prefix of the names the bundled icons are installed under for the grid to draw, so they
/// never replace a project's icon of the same name.
const PREVIEW_PREFIX: &str = "chassis.bundled.";

/// Where an icon in the grid comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The bundled [`pushrod_icons`] set.
    Bundled,
    /// A project image list, by name.
    List(String),
    /// An image or icon of the resource file, chosen by reference.
    Resource,
}

/// One icon the picker offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The icon's name, which the search matches.
    pub name: String,
    /// Where it comes from.
    pub source: Source,
    /// The image path the grid draws.
    pub preview: String,
}

impl Choice {
    /// Returns the text of the icon's tooltip.
    ///
    /// # Returns
    ///
    /// The name and where it comes from, such as `save (bundled)`.
    pub fn tooltip(&self) -> String {
        match &self.source {
            Source::Bundled => format!("{} (bundled)", self.name),
            Source::List(list) => format!("{} ({list})", self.name),
            Source::Resource => self.name.clone(),
        }
    }

    /// Returns what the property is set to, when nothing has to be added to the project.
    ///
    /// # Returns
    ///
    /// `@images.NAME` or `@icons.NAME` for a resource, else `icon:NAME`.
    pub fn value(&self) -> String {
        match self.source {
            Source::Resource => self.name.clone(),
            Source::Bundled | Source::List(_) => icon(&self.name),
        }
    }
}

/// What the open picker is choosing for, and what it shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IconPicker {
    /// The property being chosen; `None` while the picker is closed.
    pub property: Option<String>,
    /// Every icon offered.
    pub choices: Vec<Choice>,
    /// What the search field holds.
    pub query: String,
    /// The page of the grid shown, from 0.
    pub page: usize,
}

impl IconPicker {
    /// Returns the icons the search matches, ignoring case.
    ///
    /// # Returns
    ///
    /// The icons whose names contain the query; all of them for an empty query.
    pub fn matching(&self) -> Vec<&Choice> {
        let query = self.query.trim().to_lowercase();

        self.choices
            .iter()
            .filter(|c| c.name.to_lowercase().contains(&query))
            .collect()
    }

    /// Returns how many pages the matching icons take.
    ///
    /// # Returns
    ///
    /// At least 1.
    pub fn pages(&self) -> usize {
        self.matching().len().div_ceil(PAGE).max(1)
    }

    /// Returns the icon a cell of the page shows.
    ///
    /// # Arguments
    ///
    /// * `cell` - The cell, from 0.
    ///
    /// # Returns
    ///
    /// The icon, or `None` for an empty cell.
    pub fn at(&self, cell: usize) -> Option<&Choice> {
        self.matching().get(self.page * PAGE + cell).copied()
    }
}

/// The IDs of the picker's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconPickerIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The search field.
    pub search: WidgetId,
    /// The grid's cells, row by row.
    pub cells: [WidgetId; PAGE],
    /// The note shown when nothing matches.
    pub empty: WidgetId,
    /// The button that clears the property.
    pub none: WidgetId,
    /// The previous page button.
    pub previous: WidgetId,
    /// The page number.
    pub page: WidgetId,
    /// The next page button.
    pub next: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// Returns whether a property holds an icon: `icon`, a name ending in `_icon`, or an image
/// button's `image`, holding text.
///
/// # Arguments
///
/// * `type_name` - The widget's registered type name.
/// * `property` - The introspected property.
///
/// # Returns
///
/// `true` for a property the picker chooses.
pub fn is_icon_property(type_name: &str, property: &Property) -> bool {
    let name = property.name.as_str();

    property.kind == PropertyKind::Text
        && (name == "icon"
            || name.ends_with("_icon")
            || (type_name == "pushrod.image_button" && name == "image"))
}

/// Lists the icons a resource file's project can choose from: its image lists' icons, the
/// bundled set, then its images and icons.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The icons.  A name in two lists is listed once, for the later list, which is the one
/// `icon:NAME` draws.
pub fn choices(file: &FormFile) -> Vec<Choice> {
    let mut listed: Vec<Choice> = Vec::new();

    for entry in &file.resources.image_lists {
        for item in &entry.value.icons {
            listed.retain(|c| c.name != item.name);
            listed.push(Choice {
                name: item.name.clone(),
                source: Source::List(entry.name.clone()),
                preview: icon(&item.name),
            });
        }
    }

    listed.extend(pushrod_icons::NAMES.iter().map(|name| Choice {
        name: (*name).to_string(),
        source: Source::Bundled,
        preview: icon(&format!("{PREVIEW_PREFIX}{name}")),
    }));

    let resource = |name: String, image: Option<u32>| {
        let (key, _) = images::picture(file, image?)?;

        Some(Choice {
            name,
            source: Source::Resource,
            preview: key,
        })
    };

    listed.extend(file.resources.images.iter().filter_map(|e| {
        resource(
            format!("{}{}", images::REFERENCE_PREFIX, e.name),
            Some(e.id),
        )
    }));
    listed.extend(file.resources.icons.iter().filter_map(|e| {
        resource(
            format!("{}{}", icons::REFERENCE_PREFIX, e.name),
            Some(e.value.image),
        )
    }));
    listed
}

/// Draws a bundled icon as a PNG file.
///
/// # Arguments
///
/// * `name` - The icon's name, one of [`pushrod_icons::NAMES`].
/// * `pixels` - The image's width and height.
///
/// # Returns
///
/// The file's bytes, or `None` for a name not in the set.
fn bundled_png(name: &str, pixels: u32) -> Option<Vec<u8>> {
    pushrod_icons::render(name, pixels)?.encode_png().ok()
}

/// Adds a bundled icon to the project: its 1x and 2x images, and an entry in the [`LIST_NAME`]
/// image list, which is made if there is none.  An icon the project already has is used again.
///
/// A list named [`LIST_NAME`] of another size, or not monochrome, is left alone and `ICONS_2`
/// (and so on) is used.  When another list has a different picture under the same name, the icon
/// is added as `save-2` (and so on).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The icon's name in the bundled set.
///
/// # Returns
///
/// The name `icon:NAME` draws it by.
///
/// # Errors
///
/// A message if the name is not in the set or the resource file cannot take more resources.
pub fn add_bundled(file: &mut FormFile, name: &str) -> Result<String, String> {
    let missing = || format!("There is no bundled icon named {name}");
    let standard = bundled_png(name, ICON_SIZE).ok_or_else(missing)?;
    let sharp = bundled_png(name, ICON_SIZE * 2).ok_or_else(missing)?;
    let holds = |file: &FormFile, item: &ImageListIcon| {
        file.resources
            .images
            .get(item.image)
            .is_some_and(|image| image.value == standard)
    };
    let taken: Vec<&ImageListIcon> = file
        .resources
        .image_lists
        .iter()
        .flat_map(|e| &e.value.icons)
        .collect();

    // `icon:NAME` draws the last list's icon of that name, so only that picture counts.
    let drawn = |name: &str| taken.iter().rev().find(|item| item.name == name);

    if let Some(found) = taken
        .iter()
        .find(|item| holds(file, item) && drawn(&item.name).is_some_and(|last| holds(file, last)))
    {
        return Ok(found.name.clone());
    }

    let mut unused = name.to_string();
    let mut number = 2;

    while taken.iter().any(|item| item.name == unused) {
        unused = format!("{name}-{number}");
        number += 1;
    }

    let mut list_name = LIST_NAME.to_string();
    let mut number = 2;
    let list = loop {
        let found = file
            .resources
            .image_lists
            .iter()
            .find(|e| e.name == list_name);

        match found {
            Some(e) if e.value.size == ICON_SIZE && e.value.monochrome => break Some(e.id),
            Some(_) => {
                list_name = format!("{LIST_NAME}_{number}");
                number += 1;
            }
            None => break None,
        }
    };
    let base = format!("ICON_{}", name.to_uppercase().replace('-', "_"));
    let mut import = |base: &str, data: Vec<u8>| {
        let added = images::import_bytes(file, base, data).map_err(|e| e.to_string())?;

        file.resources
            .images
            .iter()
            .find(|e| e.name == added)
            .map(|e| e.id)
            .ok_or_else(|| format!("The image {added} was not added"))
    };
    let image = import(&base, standard)?;
    let image_2x = import(&format!("{base}_2X"), sharp)?;
    let item = ImageListIcon::new(&unused, image, Some(image_2x));

    match list.and_then(|id| file.resources.image_lists.get_mut(id)) {
        Some(list) => list.icons.push(item),
        None => {
            file.resources
                .image_lists
                .add(
                    &list_name,
                    ImageListResource::new(ICON_SIZE, true, vec![item]),
                )
                .map_err(|e| e.to_string())?;
        }
    }

    Ok(unused)
}

/// Builds the picker, hidden, as a child of the window's root.  The caller marks it floating so
/// the window's layout leaves it where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The picker's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> IconPickerIds {
    let mut previews = ImageList::new("chassis-bundled", ICON_SIZE, true);

    for name in pushrod_icons::NAMES {
        if let (Some(standard), sharp) = (
            bundled_png(name, ICON_SIZE),
            bundled_png(name, ICON_SIZE * 2),
        ) {
            // The names are unique, so the push cannot fail.
            let _ = previews.push(&format!("{PREVIEW_PREFIX}{name}"), standard, sharp);
        }
    }

    previews.install();

    let mut panel = Panel::new().size(PICKER_W, PICKER_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = PICKER_W - 2 * INSET as u32;
    let label = |x: i32, y: i32, width: u32| {
        let mut text = Text::new("").at(x, y).size(width, 20);

        text.set_color(Color::WHITE);
        text
    };
    let title = engine.add_child_widget(root, label(INSET, 12, line));
    let search = engine.add_child_widget(
        root,
        TextField::new()
            .placeholder("Search icons")
            .at(INSET, 40)
            .size(line, 26),
    );
    let cells = std::array::from_fn(|i| {
        let x = INSET + (i % COLUMNS) as i32 * PITCH;
        let y = GRID_Y + (i / COLUMNS) as i32 * PITCH;
        let cell =
            engine.add_child_widget(root, ImageButton::new("", "").at(x, y).size(CELL, CELL));

        add_behavior(engine.widgets(), cell, Behavior::DISMISSES_DIALOG);
        cell
    });
    let empty = engine.add_child_widget(root, label(INSET, GRID_Y, line));
    let mut button = |text: &str, x: i32, width: u32| {
        engine.add_child_widget(root, Button::new(text).at(x, BUTTONS_Y).size(width, 28))
    };
    let none = button("None", INSET, 64);
    let previous = button("<", 108, 32);
    let next = button(">", 212, 32);
    let cancel = button("Cancel", PICKER_W as i32 - INSET - 64, 64);
    let page = engine.add_child_widget(root, label(152, BUTTONS_Y + 4, 52));

    add_behavior(engine.widgets(), none, Behavior::DISMISSES_DIALOG);
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    IconPickerIds {
        root,
        title,
        search,
        cells,
        empty,
        none,
        previous,
        page,
        next,
        cancel,
    }
}

/// Connects the picker's search field and page buttons.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The picker's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: IconPickerIds) {
    engine.on_text_change(ids.search, |state: &mut ChassisState, ui| {
        let ids = state.ids.icon_picker;
        let query = ui
            .widgets()
            .get_as::<TextField>(ids.search)
            .map(|field| field.text().to_string())
            .unwrap_or_default();

        if state.icon_picker.query != query {
            state.icon_picker.query = query;
            state.icon_picker.page = 0;
            show(ui.widgets(), &ids, &state.icon_picker);
        }
    });
    engine.on_click(ids.previous, |state: &mut ChassisState, ui| {
        state.icon_picker.page = state.icon_picker.page.saturating_sub(1);
        show(ui.widgets(), &state.ids.icon_picker, &state.icon_picker);
    });
    engine.on_click(ids.next, |state: &mut ChassisState, ui| {
        state.icon_picker.page = (state.icon_picker.page + 1).min(state.icon_picker.pages() - 1);
        show(ui.widgets(), &state.ids.icon_picker, &state.icon_picker);
    });
}

/// Makes the grid show its page of the matching icons.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The picker's widgets.
/// * `picker` - What to show.
pub fn show(cache: &mut WidgetCache, ids: &IconPickerIds, picker: &IconPicker) {
    for (i, &cell) in ids.cells.iter().enumerate() {
        let choice = picker.at(i);
        let preview = choice.map(|c| c.preview.clone()).unwrap_or_default();

        // An image button always has an `image` property that takes text.
        let _ = cache.set_property(cell, "image", &PropertyValue::Text(preview));

        if let Some(widget) = cache.get_mut(cell) {
            widget.set_tooltip(&choice.map(Choice::tooltip).unwrap_or_default());
            widget.set_hidden(choice.is_none());
        }
    }

    let pages = picker.pages();

    for (id, enabled) in [
        (ids.previous, picker.page > 0),
        (ids.next, picker.page + 1 < pages),
    ] {
        if let Some(button) = cache.get_mut(id) {
            button.set_enabled(enabled);
        }
    }

    for (id, text) in [
        (ids.page, format!("{} / {pages}", picker.page + 1)),
        (
            ids.empty,
            if picker.matching().is_empty() {
                "No icon matches".to_string()
            } else {
                String::new()
            },
        ),
    ] {
        if let Some(label) = cache.get_as_mut::<Text>(id) {
            label.set_text(text);
        }
    }

    if let Some(empty) = cache.get_mut(ids.empty) {
        empty.set_hidden(!picker.matching().is_empty());
    }
}

/// Opens the picker for a property of the inspected widget.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `property` - The property's name.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>, property: &str) {
    let ids = state.ids.icon_picker;
    let Some(file) = &state.resources else {
        return;
    };

    if ui.widgets().top_modal().is_some() {
        return;
    }

    loader::install_image_lists(file);
    state.icon_picker = IconPicker {
        property: Some(property.to_string()),
        choices: choices(file),
        ..IconPicker::default()
    };

    let window: Size = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());
    let name = state.properties.snapshot().name;
    let cache = ui.widgets();

    if let Some(root) = cache.get_mut(ids.root) {
        root.set_origin(point(
            (window.w.saturating_sub(PICKER_W) / 2) as i32,
            (window.h.saturating_sub(PICKER_H) / 3) as i32,
        ));
    }

    if let Some(title) = cache.get_as_mut::<Text>(ids.title) {
        title.set_text(format!("Choose an icon for {name}"));
    }

    if let Some(search) = cache.get_as_mut::<TextField>(ids.search) {
        search.set_text("");
    }

    show(cache, &ids, &state.icon_picker);

    if ui
        .open_modal(ids.root, |state: &mut ChassisState, ui, by| {
            dismissed(state, ui, by);
        })
        .is_err()
    {
        state.icon_picker = IconPicker::default();
    }
}

/// Applies what closed the picker: a cell's icon, or nothing for **None**; **Cancel** changes
/// nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `by` - The widget that dismissed the dialog.
fn dismissed(state: &mut ChassisState, ui: &mut Ui<ChassisState>, by: WidgetId) {
    let ids = state.ids.icon_picker;
    let picker = std::mem::take(&mut state.icon_picker);
    let Some(property) = &picker.property else {
        return;
    };

    if by == ids.none {
        choose(state, ui, property, None);
    } else if let Some(choice) = ids
        .cells
        .iter()
        .position(|&cell| cell == by)
        .and_then(|cell| picker.at(cell))
    {
        choose(state, ui, property, Some(choice));
    }
}

/// Sets a property of the inspected widget to an icon, as one undoable step; a bundled icon is
/// added to the project first.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `property` - The property's name.
/// * `choice` - The icon; `None` clears the property.
pub fn choose(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    property: &str,
    choice: Option<&Choice>,
) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let value = match choice {
        Some(c) if c.source == Source::Bundled => match add_bundled(&mut file, &c.name) {
            Ok(name) => icon(&name),
            Err(message) => {
                state.message = message;
                app::refresh_status(ui.widgets(), state);
                return;
            }
        },
        Some(c) => c.value(),
        None => String::new(),
    };
    let Some(old) = ui
        .widgets()
        .get_as::<PropertyGrid>(state.ids.inspector.grid)
        .and_then(|grid| grid.value(property).cloned())
    else {
        return;
    };
    let new = PropertyValue::Text(value);

    // The property may already name an icon the project has yet to be given.
    if old == new && state.resources.as_ref() == Some(&file) {
        return;
    }

    if let Some(edit) = InspectorEdit::with_file(state, file, property, &old, &new) {
        ui.push_command(edit, state);
        resource_commands::sync_history(state, ui);
    }
}
