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

//! # The string table editor
//!
//! Opening **Strings** from the project drawer shows the resource file's strings in the editor
//! pane, in place of the Designer and Code tabs:
//!
//! ```text
//!   Panel (the page; hidden until Strings is opened)
//!    ├── add      Button      Add      a new string, NEW_STRING, whose name is then edited
//!    ├── rename   Button      Rename   edits the selected string's name in place
//!    ├── delete   Button      Delete   asks first; warns and keeps a string that is used
//!    ├── add_language     Button  Add Language     (second row) asks for a language tag, such as fr
//!    ├── remove_language  Button  Remove Language  (second row) removes the language being previewed
//!    ├── missing          Button  Missing          (second row) lists untranslated strings in the output panel
//!    ├── search   TextField   shows only the strings whose name or text holds what is typed
//!    ├── table    TableView   Name | ID | Text | one column per language, one row per string
//!    └── field    TextField   floats over the cell being edited; hidden otherwise
//! ```
//!
//! Double-clicking a row (or **Return**) edits its text in place; **Rename** edits its name.
//!
//! ## Languages
//!
//! The **Text** column is the project's default language.  **Add Language** adds a column for
//! another language ([`languages`]), and **View ▸ Preview
//! Language** picks the language the designer shows forms in.  While a language is previewed,
//! double-clicking a row (or **Return**) edits the string in that language's column instead of
//! the **Text** column, and **Remove Language** removes that language.  Clearing a translation
//! leaves the string untranslated: it shows its default text, and **Missing** lists it.
//! **Return** (or clicking elsewhere) keeps the edit, **Escape** throws it away.  A name is
//! checked as an identifier and must be unused; a refused name leaves the field open and says
//! why in the status bar.  Each change is one step on the undo stack.
//!
//! ```mermaid
//! flowchart LR
//!     open[Open Strings] --> table[Table: Name, ID, Text, languages]
//!     table -->|double-click or Return| text[Edit the text in place, or the previewed language's]
//!     table -->|Rename| name[Edit the name in place]
//!     text -->|Return| edit[One undoable change]
//!     name -->|Return, valid name| edit
//!     name -->|Return, refused name| stay[Field stays open; status bar says why]
//!     text -->|Escape| cancel[No change]
//!     name -->|Escape| cancel
//!     table -->|Delete| used{Used by an alert or a widget?}
//!     used -->|yes| warn[Warning lists the users; nothing is deleted]
//!     used -->|no| confirm[Delete or Cancel]
//! ```
//!
//! A widget property can refer to a string instead of holding text ([`FormValue::String`]); the
//! loader gives the widget the string's text.  [`set_string_ref`] and [`clear_string_ref`] make
//! and remove such a reference, and [`reference_label`] is how one is shown: `@strings.NAME`.
//! [`widget_users`] lists the widgets that refer to a string, which is why it cannot be deleted.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, FormValue};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::paint::TextJustify;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::table_view::{TableColumn, TableModel, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

use pushrod_extra_widgets::log_view::LogLevel;

use crate::app::{self, ChassisState, FLOATING};
use crate::build::OutputLine;
use crate::editors::{references, table};
use crate::output_panel;
use crate::project::languages::{self, MAX_LANGUAGES};
use crate::project::resources::{self, ResourceError, ResourceKind};
use crate::resource_commands::{self, NameRequest};

/// The page's background: white, as the Code page.
pub const PAGE_COLOR: Color = Color::WHITE;

/// The space around the page's contents and between the buttons, in pixels.
const INSET: i32 = 8;

/// The height of the button row, in pixels.
const BAR_H: u32 = 26;

/// The width of the Add, Rename, Delete, and Missing buttons, in pixels.
const BUTTON_W: u32 = 76;

/// The width of the Add Language and Remove Language buttons, in pixels.
const LANGUAGE_BUTTON_W: u32 = 140;

/// The widths of the buttons, left to right: the top row (Add, Rename, Delete), then the
/// language row (Add Language, Remove Language, Missing).
const BUTTON_WIDTHS: [[u32; 3]; 2] = [
    [BUTTON_W, BUTTON_W, BUTTON_W],
    [LANGUAGE_BUTTON_W, LANGUAGE_BUTTON_W, BUTTON_W],
];

/// The width of the search field, in pixels.
const SEARCH_W: u32 = 240;

/// The height of a table row, in pixels.
pub const ROW_H: u32 = 22;

/// The width of the frame a table view draws around its header and rows.
const TABLE_FRAME: i32 = 1;

/// The room a text field leaves around its edit area for the focus ring.
const FIELD_RING: i32 = 2;

/// The height of the table's header, in pixels.
pub const HEADER_H: u32 = 24;

/// The width of the Name column, in pixels.
const NAME_W: u32 = 200;

/// The width of the ID column, in pixels.
const ID_W: u32 = 60;

/// The width of the Text column, in pixels.
const TEXT_W: u32 = 420;

/// The narrowest the Text column and a language's column get when they share the table's width,
/// in pixels.
const MIN_LANGUAGE_W: u32 = 80;

/// The room the table's frame and vertical scroll bar take from its columns, in pixels.
const TABLE_CHROME_W: u32 = 2 * TABLE_FRAME as u32 + 16;

/// The most rows the table shows at once; the row pool is made this large, so a tall window
/// shows every row it has room for.
const MAX_VISIBLE_ROWS: usize = 120;

/// The Name column's position.
pub const NAME_COLUMN: usize = 0;

/// The ID column's position.
pub const ID_COLUMN: usize = 1;

/// The Text column's position.
pub const TEXT_COLUMN: usize = 2;

/// The position of the first language's column; the others follow it in the order the
/// languages were added.
pub const FIRST_LANGUAGE_COLUMN: usize = 3;

/// The name a new string starts with; a number follows when it is taken (`NEW_STRING_2`).
pub const NEW_STRING: &str = "NEW_STRING";

/// What a string reference shows before the string's name: `@strings.SAVE_FAILED`.
pub const REFERENCE_PREFIX: &str = "@strings.";

/// One string, as a row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringRow {
    /// The string's ID, assigned once and never reused.
    pub id: u32,
    /// The string's name, an identifier such as `SAVE_FAILED`.
    pub name: String,
    /// The string's text, in the project's default language.
    pub text: String,
    /// The string's translations, one per language in the order the languages were added;
    /// empty where it is untranslated.
    pub translations: Vec<String>,
}

impl StringRow {
    /// Returns the row's cells, in column order.
    ///
    /// # Returns
    ///
    /// The name, the ID, the text, and one translation per language.
    pub fn cells(&self) -> Vec<String> {
        [self.name.clone(), self.id.to_string(), self.text.clone()]
            .into_iter()
            .chain(self.translations.iter().cloned())
            .collect()
    }
}

/// Returns the strings to show: those whose name, text, or a translation holds the search,
/// ignoring case, in ID order.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `search` - What to look for; empty (or only spaces) shows every string.
///
/// # Returns
///
/// The matching strings.
pub fn rows(file: &FormFile, search: &str) -> Vec<StringRow> {
    let search = search.trim().to_lowercase();
    let holds = |text: &str| text.to_lowercase().contains(&search);
    let mut rows: Vec<StringRow> = file
        .resources
        .strings
        .iter()
        .map(|e| StringRow {
            id: e.id,
            name: e.name.clone(),
            text: e.value.clone(),
            translations: file
                .resources
                .translations
                .iter()
                .map(|t| t.strings.get(&e.id).cloned().unwrap_or_default())
                .collect(),
        })
        .filter(|row| {
            search.is_empty()
                || holds(&row.name)
                || holds(&row.text)
                || row.translations.iter().any(|t| holds(t))
        })
        .collect();

    rows.sort_by_key(|row| row.id);
    rows
}

/// Returns an unused name for a new string: `NEW_STRING`, else `NEW_STRING_2`, `NEW_STRING_3`,
/// and so on.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The name.
pub fn new_string_name(file: &FormFile) -> String {
    let taken = |name: &str| resources::id_of(file, ResourceKind::Strings, name).is_some();

    if !taken(NEW_STRING) {
        return NEW_STRING.to_string();
    }

    (2..)
        .map(|n| format!("{NEW_STRING}_{n}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// Adds a string with an unused name ([`new_string_name`]) and empty text.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The new string's name.
///
/// # Errors
///
/// A [`ResourceError`] if the string table cannot take another string.
pub fn add_string(file: &mut FormFile) -> Result<String, ResourceError> {
    let name = new_string_name(file);

    resources::add(file, ResourceKind::Strings, &name)?;
    Ok(name)
}

/// Changes a string's text.  Its name and ID stay the same, so everything that uses it shows
/// the new text.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The string's name.
/// * `text` - The new text.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no string with that name.
pub fn set_text(file: &mut FormFile, name: &str, text: &str) -> Result<(), ResourceError> {
    let id = resources::id_of(file, ResourceKind::Strings, name)
        .ok_or_else(|| ResourceError(format!("There is no string named {name}")))?;

    if let Some(value) = file.resources.strings.get_mut(id) {
        *value = text.to_string();
    }

    Ok(())
}

/// Returns how a reference to a string is shown, such as in the inspector.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `id` - The string's ID.
///
/// # Returns
///
/// `@strings.NAME`, or `None` if no string has that ID.
pub fn reference_label(file: &FormFile, id: u32) -> Option<String> {
    file.resources
        .strings
        .get(id)
        .map(|e| format!("{REFERENCE_PREFIX}{}", e.name))
}

/// Makes a widget's property refer to a string: the widget shows the string's text, and
/// follows it when the text changes.  Any earlier value of the property is replaced.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
/// * `property` - The property's name, such as `text`.
/// * `name` - The string's name.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such widget or string.
pub fn set_string_ref(
    file: &mut FormFile,
    object: u32,
    property: &str,
    name: &str,
) -> Result<(), ResourceError> {
    let id = resources::id_of(file, ResourceKind::Strings, name)
        .ok_or_else(|| ResourceError(format!("There is no string named {name}")))?;

    references::set_property(file, object, property, FormValue::String(id))
}

/// Makes a widget's property hold text again instead of referring to a string.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
/// * `property` - The property's name, such as `text`.
/// * `text` - The text the property holds from now on.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such widget.
pub fn clear_string_ref(
    file: &mut FormFile,
    object: u32,
    property: &str,
    text: &str,
) -> Result<(), ResourceError> {
    references::set_property(file, object, property, FormValue::Text(text.to_string()))
}

/// Returns the widgets whose properties refer to a string.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The string's name.
///
/// # Returns
///
/// One description per property that refers to it, such as `widget OK_BUTTON (text)`; a widget
/// without an ID name is `widget 3 (text)`.  Empty when no widget uses it.
pub fn widget_users(file: &FormFile, name: &str) -> Vec<String> {
    let Some(id) = resources::id_of(file, ResourceKind::Strings, name) else {
        return Vec::new();
    };

    references::widgets_using(file, |value| *value == FormValue::String(id))
}

/// Which cell of a row is being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditColumn {
    /// The string's name.
    Name,
    /// The string's text.
    Text,
    /// The string's translation into a language: its position in the project's languages
    /// ([`languages::languages`]).
    Translation(usize),
}

impl EditColumn {
    /// Returns the column's position in the table.
    ///
    /// # Returns
    ///
    /// [`NAME_COLUMN`], [`TEXT_COLUMN`], or a language's column, from
    /// [`FIRST_LANGUAGE_COLUMN`] on.
    pub fn index(self) -> usize {
        match self {
            EditColumn::Name => NAME_COLUMN,
            EditColumn::Text => TEXT_COLUMN,
            EditColumn::Translation(language) => FIRST_LANGUAGE_COLUMN + language,
        }
    }
}

/// Returns the cell double-clicking a row (or **Return**) edits: the previewed language's
/// translation, or the text when no language is previewed.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `language` - The language being previewed (**View ▸ Preview Language**); `None` for the
///   default text.
///
/// # Returns
///
/// [`EditColumn::Translation`] of the previewed language, or [`EditColumn::Text`] when none is
/// previewed or the project does not have it.
pub fn activated_column(file: &FormFile, language: Option<&str>) -> EditColumn {
    language
        .and_then(|language| {
            languages::languages(file)
                .iter()
                .position(|l| l.eq_ignore_ascii_case(language))
        })
        .map_or(EditColumn::Text, EditColumn::Translation)
}

/// Returns the width of the Text column and of each language's column: [`TEXT_W`] with no
/// languages; otherwise they share what the Name and ID columns leave of the table's width
/// equally, each at least [`MIN_LANGUAGE_W`], so every language shows in a table wide enough.
///
/// # Arguments
///
/// * `table_w` - The table's width, in pixels.
/// * `languages` - How many languages the project has.
///
/// # Returns
///
/// The width, in pixels.
pub fn text_column_width(table_w: u32, languages: usize) -> u32 {
    if languages == 0 {
        return TEXT_W;
    }

    let room = table_w.saturating_sub(NAME_W + ID_W + TABLE_CHROME_W);

    (room / (languages as u32 + 1)).max(MIN_LANGUAGE_W)
}

/// Makes a table's language columns match the project's languages: one column per language,
/// titled with its tag, after the Text column, sharing the table's width with it
/// ([`text_column_width`]).  Without languages, the Text column is set back to [`TEXT_W`] only
/// when the last language goes.
///
/// # Arguments
///
/// * `view` - The table.
/// * `languages` - The project's languages, in order.
pub fn sync_language_columns(view: &mut TableView, languages: &[String]) {
    let shown: Vec<&str> = view
        .columns()
        .iter()
        .skip(FIRST_LANGUAGE_COLUMN)
        .map(|c| c.title.as_str())
        .collect();

    let changed = shown != languages.iter().map(String::as_str).collect::<Vec<_>>();

    if changed {
        while view.columns().len() > FIRST_LANGUAGE_COLUMN {
            view.remove_column(FIRST_LANGUAGE_COLUMN);
        }

        for language in languages {
            view.add_column(TableColumn::new(language.as_str(), MIN_LANGUAGE_W));
        }
    }

    // Without languages the Text column keeps any width it was dragged to.
    if languages.is_empty() && !changed {
        return;
    }

    let width = text_column_width(view.get_size().w, languages.len());

    for column in TEXT_COLUMN..FIRST_LANGUAGE_COLUMN + languages.len() {
        if view.columns().get(column).is_some_and(|c| c.width != width) {
            view.set_column_width(column, width);
        }
    }
}

/// A cell being edited in place: which string, and which of its cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellEdit {
    /// The string's name when the edit started.
    pub name: String,
    /// The cell.
    pub column: EditColumn,
}

/// The editor's model: whether it is open, the search, and the cell being edited.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StringsEditor {
    /// The editor is shown in place of the Designer and Code tabs.
    pub open: bool,
    /// What the search field holds.
    pub search: String,
    /// The cell being edited in place; `None` when none is.
    pub editing: Option<CellEdit>,
}

/// The IDs of the editor's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringsEditorIds {
    /// The page, a child of the editor pane.
    pub root: WidgetId,
    /// The Add button.
    pub add: WidgetId,
    /// The Rename button.
    pub rename: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The Add Language button.
    pub add_language: WidgetId,
    /// The Remove Language button.
    pub remove_language: WidgetId,
    /// The Missing button, which lists the missing translations.
    pub missing: WidgetId,
    /// The search field.
    pub search: WidgetId,
    /// The table of strings.
    pub table: WidgetId,
    /// The field that floats over the cell being edited.
    pub field: WidgetId,
}

/// The page's layout: the buttons and search field in a row at the top, the table filling the
/// rest.  The edit field floats and keeps the position it is given over the cell being edited
/// ([`cell_rect`]).
#[derive(Debug, Default)]
pub struct StringsLayout;

impl Layout for StringsLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places Add, Rename, and Delete at the left of the top row and the search field at its
    /// right, Add Language, Remove Language, and Missing in a row under them, and the table
    /// under that.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children: the six buttons, the search field, the table, and
    ///   (while editing) the floating field, which gets no rectangle.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child that is not floating.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let top = bounds.y + INSET;
        let search_w = SEARCH_W.min(bounds.w.saturating_sub(2 * INSET as u32));
        let search_x = bounds.x + bounds.w as i32 - INSET - search_w as i32;
        let table_y = top + BUTTON_WIDTHS.len() as i32 * (BAR_H as i32 + INSET);
        let table = Rect::new(
            bounds.x + INSET,
            table_y,
            bounds.w.saturating_sub(2 * INSET as u32),
            (bounds.y + bounds.h as i32 - INSET - table_y).max(0) as u32,
        );

        let buttons: Vec<Rect> = BUTTON_WIDTHS
            .iter()
            .enumerate()
            .flat_map(|(row, widths)| {
                let y = top + row as i32 * (BAR_H as i32 + INSET);

                widths.iter().enumerate().map(move |(i, &w)| {
                    let before: u32 = widths[..i].iter().sum();

                    Rect::new(
                        bounds.x + INSET + before as i32 + i as i32 * INSET,
                        y,
                        w,
                        BAR_H,
                    )
                })
            })
            .collect();

        children
            .iter()
            .filter(|child| child.params.stretch != FLOATING)
            .enumerate()
            .map(|(i, _)| match buttons.get(i) {
                Some(&rect) => rect,
                None if i == buttons.len() => Rect::new(search_x, top, search_w, BAR_H),
                None => table,
            })
            .collect()
    }
}

/// Adds the editor's page to the editor pane, hidden, after the Designer and Code tabs.
///
/// The pane's layout places its visible children, so while the page is shown (and the tabs
/// hidden) it fills the pane as the tab view does.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
///
/// # Returns
///
/// The editor's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> StringsEditorIds {
    let mut page = Panel::new().size(TEXT_W, TEXT_W);

    page.set_color(PAGE_COLOR);
    page.set_hidden(true);
    page.set_layout(Box::new(StringsLayout));

    let root = engine.add_child_widget(pane, page);
    let button = |label: &str, width: u32| Button::new(label).size(width, BAR_H);
    let add = engine.add_child_widget(root, button("Add", BUTTON_W));
    let rename = engine.add_child_widget(root, button("Rename", BUTTON_W));
    let delete = engine.add_child_widget(root, button("Delete", BUTTON_W));
    let add_language = engine.add_child_widget(root, button("Add Language", LANGUAGE_BUTTON_W));
    let remove_language =
        engine.add_child_widget(root, button("Remove Language", LANGUAGE_BUTTON_W));
    let missing = engine.add_child_widget(root, button("Missing", BUTTON_W));
    let search = engine.add_child_widget(
        root,
        TextField::search()
            .placeholder("Search strings")
            .size(SEARCH_W, BAR_H),
    );
    let table = TableView::new(VecTable::new(Vec::<[String; 3]>::new()))
        .row_height(ROW_H)
        .header_height(HEADER_H)
        .max_visible_rows(MAX_VISIBLE_ROWS)
        .column(TableColumn::new("Name", NAME_W))
        .column(TableColumn::new("ID", ID_W).align(TextJustify::Right))
        .column(TableColumn::new("Text", TEXT_W))
        .max_columns(FIRST_LANGUAGE_COLUMN + MAX_LANGUAGES);
    let table = engine.add_child_widget(root, table);
    let mut field = TextField::new().size(TEXT_W, ROW_H);

    field.set_hidden(true);
    // Escape activates the nearest cancel widget from the focus: the field itself while it is
    // open.  Hidden, it is never found.
    field.set_behavior(field.behavior() | Behavior::CANCEL_ACTION);
    field.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..LayoutParams::default()
    });

    let field = engine.add_child_widget(root, field);

    StringsEditorIds {
        root,
        add,
        rename,
        delete,
        add_language,
        remove_language,
        missing,
        search,
        table,
        field,
    }
}

/// Connects the editor's widgets to the application: the buttons (including the language
/// buttons), the search, the table's activation, and the edit field's Return and Escape.  The edit field is its own cancel
/// widget, so Escape in it activates it, which throws the edit away.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The editor's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: StringsEditorIds) {
    engine.on_click(ids.add, |state: &mut ChassisState, ui| add(state, ui));
    engine.on_click(ids.rename, |state: &mut ChassisState, ui| {
        begin_edit(state, ui, EditColumn::Name);
    });
    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        if let Some(name) = selected_name(ui.widgets(), &state.ids.strings) {
            resource_commands::confirm_delete(state, ui, ResourceKind::Strings, &name);
        }
    });
    engine.on_click(ids.add_language, |state: &mut ChassisState, ui| {
        if state.resources.is_some() {
            resource_commands::ask_name(state, ui, NameRequest::AddLanguage);
        }
    });
    engine.on_click(ids.remove_language, |state: &mut ChassisState, ui| {
        remove_language(state, ui);
    });
    engine.on_click(ids.missing, |state: &mut ChassisState, ui| {
        show_missing(state, ui);
    });
    engine.on_text_change(ids.search, |state: &mut ChassisState, ui| {
        state.strings.search = ui
            .widgets()
            .get_as::<TextField>(state.ids.strings.search)
            .map(TextField::text)
            .unwrap_or_default();
        app::refresh(ui, state);
    });
    engine.on_selection_change(ids.table, |state: &mut ChassisState, ui| {
        app::refresh(ui, state);
    });
    engine.on_activate(ids.table, |state: &mut ChassisState, ui| {
        let Some(file) = state.resources.as_ref() else {
            return;
        };
        let column = activated_column(file, state.designer.language());

        begin_edit(state, ui, column);
    });
    engine.on_editing_finished(ids.field, |state: &mut ChassisState, ui| {
        commit_edit(state, ui);
    });
    engine.on_activate(ids.field, |state: &mut ChassisState, ui| {
        cancel_edit(state, ui);
    });
}

/// Shows or hides the editor, and makes its widgets match the model and the resource file: the
/// table's language columns and rows, the buttons that need a selection or a previewed
/// language, and the edit field.  The application hides the Designer and Code tabs while any
/// resource editor is shown.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `editor` - The editor's model.
/// * `file` - The resource file; `None` when no project is open, which hides the editor.
/// * `language` - The language being previewed; `None` for the default text.
pub fn show(
    cache: &mut WidgetCache,
    ids: &StringsEditorIds,
    editor: &StringsEditor,
    file: Option<&FormFile>,
    language: Option<&str>,
) {
    let open = editor.open && file.is_some();

    table::set_hidden(cache, ids.root, !open);

    let Some(file) = file.filter(|_| open) else {
        table::set_hidden(cache, ids.field, true);
        return;
    };

    let project_languages = languages::languages(file);

    if let Some(view) = cache.get_as_mut::<TableView>(ids.table) {
        sync_language_columns(view, &project_languages);
    }

    let wanted = rows(file, &editor.search)
        .iter()
        .map(StringRow::cells)
        .collect();

    table::sync(cache, ids.table, wanted);

    let selected = selected_name(cache, ids).is_some();

    for button in [ids.rename, ids.delete] {
        table::set_enabled(cache, button, selected);
    }

    let previewed = matches!(activated_column(file, language), EditColumn::Translation(_));

    table::set_enabled(
        cache,
        ids.add_language,
        project_languages.len() < MAX_LANGUAGES,
    );
    table::set_enabled(cache, ids.remove_language, previewed);
    table::set_enabled(cache, ids.missing, !project_languages.is_empty());

    table::set_hidden(cache, ids.field, editor.editing.is_none());
}

/// Selects a string's row in the editor's table.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `name` - The string's name.
pub fn select(cache: &mut WidgetCache, ids: &StringsEditorIds, name: &str) {
    table::select(cache, ids.table, name);
}

/// Returns the name of the string selected in the table.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
///
/// # Returns
///
/// The name, or `None` when no row is selected.
pub fn selected_name(cache: &WidgetCache, ids: &StringsEditorIds) -> Option<String> {
    table::selected_name(cache, ids.table)
}

/// Opens the editor in place of the Designer and Code tabs.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
pub fn open(state: &mut ChassisState, host: &mut impl crate::commands::CommandHost) {
    app::close_resource_editors(state);
    state.strings.open = true;
    state.strings.editing = None;
    state.message.clear();
    app::refresh(host, state);
}

/// Closes the editor, bringing the Designer and Code tabs back.  An edit in progress is thrown
/// away.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close(state: &mut ChassisState) {
    state.strings.open = false;
    state.strings.editing = None;
}

/// Adds a string with an unused name, selects it, and starts editing its name.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn add(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match add_string(&mut file) {
        Ok(name) => {
            // A search that hides the new string would leave nothing to edit.
            state.strings.search.clear();

            if let Some(field) = ui
                .widgets()
                .get_as_mut::<TextField>(state.ids.strings.search)
            {
                field.set_text("");
            }

            resource_commands::push_edit(
                state,
                ui,
                format!("Add string {name}"),
                file,
                Some((ResourceKind::Strings, name.clone())),
            );
            select(ui.widgets(), &state.ids.strings, &name);
            begin_edit(state, ui, EditColumn::Name);
        }
        Err(error) => report(state, ui, &error.to_string()),
    }
}

/// Starts editing a cell of the selected string in place: the field floats over the cell,
/// holding its text, with the keyboard focus.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `column` - The cell to edit.
pub fn begin_edit(state: &mut ChassisState, ui: &mut Ui<ChassisState>, column: EditColumn) {
    let ids = state.ids.strings;
    let Some(row) = table::selected_row(ui.widgets(), ids.table) else {
        return;
    };
    let Some(name) = selected_name(ui.widgets(), &ids) else {
        return;
    };
    let text = ui
        .widgets()
        .get_as::<TableView>(ids.table)
        .and_then(TableView::model::<VecTable>)
        .map(|model| model.cell(row, column.index()))
        .unwrap_or_default();

    place_field(ui.widgets(), &ids, row, column);

    if let Some(field) = ui.widgets().get_as_mut::<TextField>(ids.field) {
        field.set_text(&text);
    }

    state.strings.editing = Some(CellEdit { name, column });
    app::refresh(ui, state);
    ui.widgets().set_focus(ids.field);
}

/// Returns where a cell of the table is, relative to the page.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `row` - The row.
/// * `column` - The column.
///
/// # Returns
///
/// The cell's rectangle, cut off where the rows end (at the scroll bar), or `None` if the table
/// is missing.
pub fn cell_rect(
    cache: &WidgetCache,
    ids: &StringsEditorIds,
    row: usize,
    column: usize,
) -> Option<Rect> {
    let table = cache.get_as::<TableView>(ids.table)?;
    let origin = table.get_origin();
    let columns = table.columns();
    let x: u32 = columns.iter().take(column).map(|c| c.width).sum();
    let rows_w = table
        .typed_parts()
        .rows
        .first()
        .and_then(|&row| cache.get(row))
        .map_or(table.get_size().w, |row| row.get_size().w);
    let w = columns
        .get(column)
        .map_or(TEXT_W, |c| c.width)
        .min(rows_w.saturating_sub(x));
    let visible_row = row.saturating_sub(table.top_row()) as i32;

    // The table's columns, header, and rows sit inside its one-pixel frame.
    Some(Rect::new(
        origin.x + TABLE_FRAME + x as i32,
        origin.y + TABLE_FRAME + HEADER_H as i32 + visible_row * ROW_H as i32,
        w,
        ROW_H,
    ))
}

/// Moves the edit field over a cell and sizes it to the cell.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `row` - The row.
/// * `column` - The cell's column.
fn place_field(cache: &mut WidgetCache, ids: &StringsEditorIds, row: usize, column: EditColumn) {
    let Some(rect) = cell_rect(cache, ids, row, column.index()) else {
        return;
    };

    if let Some(field) = cache.get_mut(ids.field) {
        // The field's edit area is inside the room for its focus ring: grow the field so the
        // edit area covers the cell exactly.
        field.set_origin(point(rect.x - FIELD_RING, rect.y - FIELD_RING));
        field.set_size(size(
            rect.w + 2 * FIELD_RING as u32,
            rect.h + 2 * FIELD_RING as u32,
        ));
    }
}

/// Keeps the edit in progress: the text becomes the string's text, or its new name.  A name that
/// cannot be used leaves the field open and says why in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn commit_edit(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(edit) = state.strings.editing.clone() else {
        return;
    };
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let ids = state.ids.strings;
    let typed = ui
        .widgets()
        .get_as::<TextField>(ids.field)
        .map(TextField::text)
        .unwrap_or_default();
    let (description, name, result) = match edit.column {
        EditColumn::Text => (
            format!("Edit string {}", edit.name),
            edit.name.clone(),
            set_text(&mut file, &edit.name, &typed),
        ),
        EditColumn::Translation(index) => {
            let language = languages::languages(&file)
                .get(index)
                .cloned()
                .unwrap_or_default();
            let result = languages::set_translation(&mut file, &language, &edit.name, &typed);

            (
                format!("Edit string {} ({language})", edit.name),
                edit.name.clone(),
                result,
            )
        }
        EditColumn::Name => {
            let new = typed.trim().to_string();

            (
                format!("Rename string {} to {new}", edit.name),
                new.clone(),
                resources::rename(&mut file, ResourceKind::Strings, &edit.name, &new),
            )
        }
    };

    if let Err(error) = result {
        report(state, ui, &error.to_string());
        ui.widgets().set_focus(ids.field);
        return;
    }

    state.strings.editing = None;

    if Some(&file) != state.resources.as_ref() {
        resource_commands::push_edit(
            state,
            ui,
            description,
            file,
            Some((ResourceKind::Strings, name.clone())),
        );
    }

    select(ui.widgets(), &ids, &name);
    app::refresh(ui, state);
}

/// Throws the edit in progress away.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn cancel_edit(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if state.strings.editing.take().is_some() {
        state.message.clear();
        app::refresh(ui, state);
        ui.widgets().set_focus(state.ids.strings.table);
    }
}

/// Runs **Remove Language**: removes the language being previewed, with all its translations,
/// as one undoable change, and goes back to previewing the default text.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn remove_language(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let Some(language) = state.designer.language().map(str::to_string) else {
        return;
    };

    match languages::remove_language(&mut file, &language) {
        Ok(()) => {
            state.strings.editing = None;
            app::set_preview_language(state, ui, None);
            resource_commands::push_edit(
                state,
                ui,
                format!("Remove language {language}"),
                file,
                None,
            );
        }
        Err(error) => report(state, ui, &error.to_string()),
    }
}

/// Runs **Missing**: writes the missing translations report ([`languages::missing_report`]) to
/// the output panel, and opens the panel.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn show_missing(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(file) = state.resources.as_ref() else {
        return;
    };
    let missing = languages::missing(file);
    let lines: Vec<OutputLine> =
        std::iter::once(OutputLine::new("Missing translations", LogLevel::Info))
            .chain(
                languages::missing_report(file)
                    .into_iter()
                    .zip(0..)
                    .map(|(line, index)| {
                        let complete = missing
                            .get(index)
                            .is_none_or(|language| language.strings.is_empty());

                        OutputLine::new(
                            line,
                            if complete {
                                LogLevel::Plain
                            } else {
                                LogLevel::Warning
                            },
                        )
                    }),
            )
            .collect();
    let untranslated: usize = missing.iter().map(|m| m.strings.len()).sum();

    output_panel::append(ui.widgets(), &state.ids.output, &lines);
    output_panel::show(ui.widgets(), &state.ids.workspace, true);
    report(
        state,
        ui,
        &format!("{untranslated} missing translations listed in the output panel"),
    );
}

/// Shows a message in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `message` - The message.
fn report(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: &str) {
    state.message = message.to_string();
    app::refresh_status(ui.widgets(), state);
}
