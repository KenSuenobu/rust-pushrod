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

//! # Data grid
//!
//! A table whose cells are edited in place, for data entry screens: an order's lines, a list
//! of contacts, a budget.
//!
//! A [`DataGrid`] shows the rows of a [`GridSource`] in a
//! [`TableView`], and adds a cell cursor, an editor for each column, and
//! the adding and deleting of rows.  Every change goes to the source, which can refuse it.
//!
//! ```text
//!   ┌────────────┬─────┬────────┬──────┐
//!   │ Item       │ Qty │ Price  │ Paid │
//!   ├────────────┴─────┴────────┴──────┤
//!   │ Paper        4     12.00    [x]  │
//!   │ Pens        ┏━━━━┓ 8.50     [ ]  │   the cell cursor
//!   │ Stapler     ┗━━━━┛ 15.25    [x]  │
//!   │ + new row                        │
//!   └──────────────────────────────────┘
//! ```
//!
//! # Columns and editors
//!
//! A [`GridColumn`] has a title, a width, and a [`CellEditor`]:
//!
//! | Editor | The cell holds | Edited with |
//! |---|---|---|
//! | [`CellEditor::Text`] | any text | a `TextField` over the cell |
//! | [`CellEditor::Number`] | a number | a `TextField`; text that is not a number is refused |
//! | [`CellEditor::CheckBox`] | `true` or `false` | a click on the box, or Space |
//! | [`CellEditor::Choice`] | one of the choices | a `ChoiceButton` whose list opens |
//! | [`CellEditor::Date`] | a day such as `2026-11-24`, or nothing | a [`DatePicker`] |
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Click a cell | moves the cell cursor there |
//! | Shift-click, Ctrl-click a row | selects rows, as in a table |
//! | Arrow keys, Page Up, Page Down | move the cell cursor; Shift+Up and Shift+Down select rows |
//! | Home, End | go to the first or last column |
//! | Double-click, **F2**, or typing | starts editing the cell; typing replaces what it holds |
//! | Click a check box, or **Space** on it | checks or clears it |
//! | **Return** while editing | keeps the value and moves down |
//! | **Tab**, **Shift+Tab** while editing | keeps the value and moves right or left |
//! | **Escape** while editing | leaves the cell as it was |
//! | **Delete** | deletes the selected rows, or the cursor's row ([`DataGrid::deletable`]) |
//!
//! A click elsewhere while editing keeps the value too.  A value is refused when it does not
//! suit the editor, when the [`DataGrid::validate`] closure rejects it, or when the source
//! does: after Return or Tab the editor stays open with a thick border around the cell, and
//! otherwise the cell is left as it was.
//!
//! With [`DataGrid::new_row`], a gray `+ new row` line follows the last row.  Editing it asks
//! the source for a new row and edits that one.
//!
//! # Events
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`CellEdited`] `{ id, row, column }` | the source took a new value | [`DataGridCallbacks::on_cell_edit`] |
//! | [`RowAdded`] `{ id, row }` | the source added a row | [`DataGridCallbacks::on_rows_change`] |
//! | [`RowsDeleted`] `{ id }` | the source deleted rows | [`DataGridCallbacks::on_rows_change`] |
//! | [`CellRefused`] `{ id, row, column, message }` | a value was refused | [`DataGridCallbacks::on_cell_refuse`] |
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Moving
//!     Moving --> Editing: double-click, F2, or typing
//!     Editing --> Moving: Return, Tab (CellEdited)
//!     Editing --> Moving: Escape
//!     Editing --> Editing: value refused (CellRefused)
//!     Moving --> Moving: Delete (RowsDeleted)
//!     Moving --> Editing: edit the new-row line (RowAdded)
//! ```
//!
//! # Parts
//!
//! The parts are `table` (the [`TableView`], which draws the cells and holds the selected
//! rows), `editor` (a `TextField`), `choice` (a `ChoiceButton`), `date` (a [`DatePicker`]),
//! each shown while it edits a cell, and `cursor:0` to `cursor:3` (the sides of the cell
//! cursor).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::data_grid::{CellEditor, DataGrid, DataGridCallbacks, GridColumn};
//! use pushrod_widgets::table_view::VecTable;
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(400, 200), 30);
//! let order = VecTable::new([["Paper", "4", "true"], ["Pens", "10", "false"]]);
//! let grid = DataGrid::new(order)
//!     .column(GridColumn::new("Item", 140))
//!     .column(GridColumn::new("Qty", 60).editor(CellEditor::Number))
//!     .column(GridColumn::new("Paid", 50).editor(CellEditor::CheckBox))
//!     .validate(|_row, column, text| {
//!         if column == 1 && text.parse::<f64>().is_ok_and(|qty| qty <= 0.0) {
//!             return Err("Qty must be positive".to_string());
//!         }
//!
//!         Ok(())
//!     })
//!     .new_row(true)
//!     .deletable(true);
//!
//! assert_eq!(grid.row_count(), 2);
//! assert_eq!(grid.cell(1, 0), "Pens");
//!
//! let id = engine.add_widget(grid.at(10, 10).size(330, 124));
//!
//! engine.on_cell_edit(id, |log, _ui, edited| {
//!     log.push(format!("{}, {}", edited.row, edited.column));
//! });
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify};
use pushrod::properties::{Property, core_properties, expect_bool, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::{ModelChange, RowStyle, SelectionMode};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::table_view::{TableColumn, TableModel, TableRow, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

use crate::calendar::Date;
use crate::date_picker::DatePicker;

/// The name of the table part.
const TABLE_PART: &str = "table";

/// The name of the text editor part.
const EDITOR_PART: &str = "editor";

/// The name of the choice editor part.
const CHOICE_PART: &str = "choice";

/// The name of the date editor part.
const DATE_PART: &str = "date";

/// The name of the date picker's own field part, which takes the keyboard.
const DATE_FIELD_PART: &str = "field";

/// The name of the date picker's own popover part, which holds its calendar.
const DATE_POPOVER_PART: &str = "popover";

/// The width of the table's frame, in pixels.
const FRAME: u32 = 1;

/// The room a text field keeps around its edit box for the focus ring.  An editor is this much
/// larger than its cell on every side, so the edit box covers the cell exactly.
const EDITOR_RING: u32 = 2;

/// The thickness of the cell cursor's border, in pixels.
const CURSOR_THICKNESS: u32 = 2;

/// The side of a check box in a cell, in pixels.
const CHECK_SIZE: u32 = 13;

/// The least width of the date editor, which holds a whole date and its button.
const DATE_WIDTH: u32 = 124;

/// The text of a checked check box cell.
const CHECKED: &str = "true";

/// The text of a cleared check box cell.
const UNCHECKED: &str = "false";

/// The text of the line that adds a row.
const NEW_ROW_TEXT: &str = "+ new row";

/// The color of the line that adds a row.
const NEW_ROW_COLOR: Color = Color::RGB(150, 150, 150);

/// The size of a grid made by [`DataGrid::new`]: the header and five rows.
const DEFAULT_SIZE: (u32, u32) = (330, 126);

/// The events a data grid posts, for the widget registry.
pub(crate) const DATA_GRID_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "CellEdited",
        "The user changed a cell and the source took the value.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("row", "usize"),
            PayloadField::new("column", "usize"),
        ],
    )
    .default_event()
    .with_callback("on_cell_edit"),
    EventInfo::new(
        "RowAdded",
        "The user added a row through the new-row line.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("row", "usize"),
        ],
    )
    .with_callback("on_rows_change"),
    EventInfo::new(
        "RowsDeleted",
        "The user deleted rows.",
        EventKind::Custom,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_rows_change"),
    EventInfo::new(
        "CellRefused",
        "A value the user entered was refused.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("row", "usize"),
            PayloadField::new("column", "usize"),
            PayloadField::new("message", "String"),
        ],
    )
    .with_callback("on_cell_refuse"),
];

/// Payload of the custom event posted after the user changed a cell and the [`GridSource`] took
/// the new value.  Receive it with [`DataGridCallbacks::on_cell_edit`], or with
/// `Engine::on_custom::<CellEdited, _>`, and read the value with [`DataGrid::cell`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CellEdited {
    /// The data grid.
    pub id: WidgetId,
    /// The cell's row, as the source numbers it.
    pub row: usize,
    /// The cell's column.
    pub column: usize,
}

/// Payload of the custom event posted after the user edited the new-row line and the
/// [`GridSource`] added a row.  Receive it with [`DataGridCallbacks::on_rows_change`], or with
/// `Engine::on_custom::<RowAdded, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RowAdded {
    /// The data grid.
    pub id: WidgetId,
    /// The new row, as the source numbers it.
    pub row: usize,
}

/// Payload of the custom event posted after the user pressed Delete and the [`GridSource`]
/// deleted the rows.  Receive it with [`DataGridCallbacks::on_rows_change`], or with
/// `Engine::on_custom::<RowsDeleted, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RowsDeleted {
    /// The data grid.
    pub id: WidgetId,
}

/// Payload of the custom event posted when a value the user entered is refused: it does not
/// suit the column's editor, the [`DataGrid::validate`] closure rejected it, or the
/// [`GridSource`] did.  Receive it with [`DataGridCallbacks::on_cell_refuse`], or with
/// `Engine::on_custom::<CellRefused, _>`, to show the message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CellRefused {
    /// The data grid.
    pub id: WidgetId,
    /// The cell's row, as the source numbers it.
    pub row: usize,
    /// The cell's column.
    pub column: usize,
    /// Why the value was refused.
    pub message: String,
}

/// Registers data grid callbacks on an [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait DataGridCallbacks<S> {
    /// Registers a callback that runs each time the user changes a cell and the source takes
    /// the value.
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the cell edited.
    fn on_cell_edit<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &CellEdited) + 'static;

    /// Registers a callback that runs each time the user adds a row or deletes rows.  Read the
    /// rows with [`DataGrid::row_count`] and [`DataGrid::cell`].
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the grid's ID.
    fn on_rows_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;

    /// Registers a callback that runs each time a value the user entered is refused, to show
    /// why.
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the cell with the
    ///   message.
    fn on_cell_refuse<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &CellRefused) + 'static;
}

impl<S: 'static> DataGridCallbacks<S> for Engine<S> {
    /// See [`DataGridCallbacks::on_cell_edit`].
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - The callback.
    fn on_cell_edit<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &CellEdited) + 'static,
    {
        self.on_custom::<CellEdited, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, event);
            }
        });
    }

    /// See [`DataGridCallbacks::on_rows_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - The callback.
    fn on_rows_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        let callback = Rc::new(RefCell::new(callback));
        let added = Rc::clone(&callback);

        self.on_custom::<RowAdded, _>(move |state, ui, _source, event| {
            if event.id == id {
                (added.borrow_mut())(state, ui, id);
            }
        });
        self.on_custom::<RowsDeleted, _>(move |state, ui, _source, event| {
            if event.id == id {
                (callback.borrow_mut())(state, ui, id);
            }
        });
    }

    /// See [`DataGridCallbacks::on_cell_refuse`].
    ///
    /// # Arguments
    ///
    /// * `id` - The data grid.
    /// * `callback` - The callback.
    fn on_cell_refuse<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &CellRefused) + 'static,
    {
        self.on_custom::<CellRefused, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, event);
            }
        });
    }
}

/// Where a data grid gets its rows, and where its changes go.
///
/// It is a [`TableModel`], which supplies the cells as text, with three more methods for the
/// changes the user makes.  Each may refuse: the grid then leaves what it shows as it was.
/// [`VecTable`] is a ready-made source that takes every change; implement the trait for a
/// database, a file, or anything else that checks what it is given.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::data_grid::GridSource;
/// use pushrod_widgets::table_view::{TableModel, VecTable};
///
/// let mut order = VecTable::new([["Paper", "4"]]);
///
/// assert!(order.set_cell(0, 1, "6"));
/// assert_eq!(order.cell(0, 1), "6");
/// assert_eq!(order.add_row(), Some(1));
/// assert!(order.remove_rows(&[0]));
/// assert_eq!(order.row_count(), 1);
/// ```
pub trait GridSource: TableModel {
    /// Replaces a cell's text with what the user entered.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from `0` to `row_count() - 1`.
    /// * `column` - The column, as numbered in the grid.
    /// * `text` - The new text.  A check box column gives `true` or `false`, and a date column
    ///   a day such as `2026-11-24`, or nothing.
    ///
    /// # Returns
    ///
    /// `true` if the source took the text; `false` to refuse it.
    fn set_cell(&mut self, row: usize, column: usize, text: &str) -> bool;

    /// Adds an empty row, for the new-row line.  The default refuses.
    ///
    /// # Returns
    ///
    /// The new row's index, or `None` to refuse.
    fn add_row(&mut self) -> Option<usize> {
        None
    }

    /// Deletes rows.  The default refuses.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows to delete, in ascending order.
    ///
    /// # Returns
    ///
    /// `true` if the rows are gone; `false` to refuse.
    fn remove_rows(&mut self, rows: &[usize]) -> bool {
        let _ = rows;

        false
    }
}

impl GridSource for VecTable {
    /// Replaces a cell's text.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `column` - The column.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// `true`, unless there is no such row.
    fn set_cell(&mut self, row: usize, column: usize, text: &str) -> bool {
        if row >= self.row_count() {
            return false;
        }

        self.set(row, column, text);
        true
    }

    /// Adds a row of empty cells at the end.
    ///
    /// # Returns
    ///
    /// The new row's index.
    fn add_row(&mut self) -> Option<usize> {
        self.push(Vec::<String>::new());
        Some(self.row_count() - 1)
    }

    /// Deletes rows.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows to delete, in ascending order.
    ///
    /// # Returns
    ///
    /// `true` if any of the rows existed.
    fn remove_rows(&mut self, rows: &[usize]) -> bool {
        let before = self.row_count();

        // From the last one, so the rows before it keep their numbers.
        for &row in rows.iter().rev() {
            self.remove(row..row + 1);
        }

        self.row_count() != before
    }
}

/// How the cells of a [`GridColumn`] are edited.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CellEditor {
    /// Any text, typed into a text field.
    #[default]
    Text,
    /// A number, typed into a text field.  Text that is not a number is refused.
    Number,
    /// A check box: the cell's text is `true` when checked, and `false` when not.  A click on
    /// the box, or Space, changes it.
    CheckBox,
    /// One of these texts, chosen from a choice button's list.
    Choice(Vec<String>),
    /// A day written as `2026-11-24`, or nothing, entered in a date picker.
    Date,
}

impl CellEditor {
    /// Makes a choice editor from its choices.
    ///
    /// # Arguments
    ///
    /// * `choices` - The texts to choose from, in order.
    ///
    /// # Returns
    ///
    /// [`CellEditor::Choice`].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::data_grid::CellEditor;
    ///
    /// let unit = CellEditor::choice(["each", "box", "pallet"]);
    ///
    /// assert!(matches!(unit, CellEditor::Choice(choices) if choices.len() == 3));
    /// ```
    pub fn choice<I>(choices: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self::Choice(choices.into_iter().map(Into::into).collect())
    }
}

/// One column of a [`DataGrid`]: its title, its width, and how its cells are edited.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::TextJustify;
/// use pushrod_extra_widgets::data_grid::{CellEditor, GridColumn};
///
/// let price = GridColumn::new("Price", 80)
///     .editor(CellEditor::Number)
///     .align(TextJustify::Right);
///
/// assert_eq!(price.editor, CellEditor::Number);
/// assert!(!price.read_only);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct GridColumn {
    /// The header text.
    pub title: String,
    /// The width in pixels.
    pub width: u32,
    /// How the column's cells are edited.
    pub editor: CellEditor,
    /// How the column's cells and title are aligned.
    pub align: TextJustify,
    /// Whether the column's cells are shown but never edited.
    pub read_only: bool,
}

impl GridColumn {
    /// Creates a left-aligned column of text the user can edit.
    ///
    /// # Arguments
    ///
    /// * `title` - The header text.
    /// * `width` - The width in pixels.
    ///
    /// # Returns
    ///
    /// The new column.
    pub fn new(title: impl Into<String>, width: u32) -> Self {
        Self {
            title: title.into(),
            width,
            editor: CellEditor::Text,
            align: TextJustify::Left,
            read_only: false,
        }
    }

    /// Sets how the column's cells are edited.
    ///
    /// # Arguments
    ///
    /// * `editor` - The editor.
    ///
    /// # Returns
    ///
    /// The column, for chaining.
    #[must_use]
    pub fn editor(mut self, editor: CellEditor) -> Self {
        self.editor = editor;
        self
    }

    /// Sets the alignment of the title and the cells.
    ///
    /// # Arguments
    ///
    /// * `align` - The alignment.
    ///
    /// # Returns
    ///
    /// The column, for chaining.
    #[must_use]
    pub fn align(mut self, align: TextJustify) -> Self {
        self.align = align;
        self
    }

    /// Sets whether the column's cells are shown but never edited.
    ///
    /// # Arguments
    ///
    /// * `read_only` - `true` to keep the user from editing them; `false` by default.
    ///
    /// # Returns
    ///
    /// The column, for chaining.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

/// The source and the new-row line, shared by the grid and its table.
struct Shared {
    source: Box<dyn GridSource>,
    /// Whether the line that adds a row follows the last row.
    new_row: bool,
    /// Changes of the grid's own that the table has not read yet.
    pending: Vec<ModelChange>,
}

/// The model the table reads: the source's rows, then the line that adds a row.
struct SharedModel(Rc<RefCell<Shared>>);

impl TableModel for SharedModel {
    /// Returns the number of rows, the new-row line included.
    ///
    /// # Returns
    ///
    /// The row count.
    fn row_count(&self) -> usize {
        let shared = self.0.borrow();

        shared.source.row_count() + usize::from(shared.new_row)
    }

    /// Returns the text of a cell.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The source's text, or the new-row line's in its first column.
    fn cell(&self, row: usize, column: usize) -> String {
        let shared = self.0.borrow();

        if row < shared.source.row_count() {
            shared.source.cell(row, column)
        } else if column == 0 {
            NEW_ROW_TEXT.to_string()
        } else {
            String::new()
        }
    }

    /// Asks the source to sort its rows.
    ///
    /// # Arguments
    ///
    /// * `column` - The column to sort by.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        self.0.borrow_mut().source.sort(column, ascending);
    }

    /// Hands over the changes made since the last call.
    ///
    /// # Returns
    ///
    /// The grid's own changes, then the source's.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        let mut shared = self.0.borrow_mut();
        let mut changes = std::mem::take(&mut shared.pending);

        changes.extend(shared.source.take_changes());
        changes
    }
}

/// Which part edits a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Choice,
    Date,
}

impl Kind {
    /// Returns the name of the part that edits.
    fn part(self) -> &'static str {
        match self {
            Kind::Text => EDITOR_PART,
            Kind::Choice => CHOICE_PART,
            Kind::Date => DATE_PART,
        }
    }
}

/// The cell being edited.
#[derive(Debug, Clone, Copy)]
struct Edit {
    row: usize,
    column: usize,
    kind: Kind,
    /// The widget that has the keyboard while the cell is edited.
    target: WidgetId,
}

/// How editing ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// Return or Tab: a refused value keeps the editor open.
    Return,
    /// The focus or the action moved elsewhere: a refused value is dropped.
    Leave,
    /// Escape: the value is dropped.
    Cancel,
}

/// Where the cell cursor goes once editing ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    Stay,
    Down,
    Next,
    Previous,
}

/// The keys held during a press on a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Nothing,
    /// Shift: the rows from the anchor to the row pressed are selected.
    Extend,
    /// Ctrl, or the GUI key: the table selects the row pressed, or takes it out.
    Toggle,
}

/// A step of the cell cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
}

/// What the user asked for, done at the next sync, when the parts can be reached.
#[derive(Debug, Clone)]
enum Request {
    /// A press on one of the table's rows.
    Press {
        part: WidgetId,
        /// Where, relative to the grid.
        at: Point,
        count: u8,
        held: Held,
    },
    Move(Step, bool),
    /// Edit the cursor's cell, starting from this text if the user typed it.
    Edit(Option<String>),
    Toggle,
    Delete,
    Finish(Finish, After),
    /// End the editing, keeping the value, wherever the keyboard is.
    End,
    /// The choice editor's selection changed.
    Picked,
    /// Scroll the cursor's row into view.
    Reveal,
}

/// Where the table's cells are, relative to the grid.
#[derive(Debug, Clone)]
struct View {
    top: usize,
    visible: usize,
    row_height: u32,
    header: u32,
    /// Where the first column starts.
    left: i32,
    /// The width the columns share.
    width: u32,
    widths: Vec<u32>,
}

impl View {
    /// Returns a cell's rectangle, or `None` if it is not in view.
    fn cell_rect(&self, row: usize, column: usize) -> Option<Rect> {
        let slot = row.checked_sub(self.top).filter(|&s| s < self.visible)?;
        let x: u32 = self.widths.get(..column)?.iter().sum();
        let width = (*self.widths.get(column)?).min(self.width.checked_sub(x)?);

        (width > 0).then(|| {
            Rect::new(
                self.left + x as i32,
                (FRAME + self.header + slot as u32 * self.row_height) as i32,
                width,
                self.row_height,
            )
        })
    }

    /// Returns the column at a horizontal position, relative to the grid.
    fn column_at(&self, x: i32) -> Option<usize> {
        let mut edge = self.left;

        if x < edge || x >= self.left + self.width as i32 {
            return None;
        }

        self.widths.iter().position(|&width| {
            edge += width as i32;
            x < edge
        })
    }
}

/// Returns where the check box is in a cell, or in the area a cell painter is given.
fn check_square(area: Rect) -> Rect {
    Rect::new(
        area.x + (area.w as i32 - CHECK_SIZE as i32) / 2,
        area.y + (area.h as i32 - CHECK_SIZE as i32) / 2,
        CHECK_SIZE,
        CHECK_SIZE,
    )
}

/// Draws a check box cell: a box in the middle, with a check mark when the text is `true`.
/// Any other text than `true` and `false` draws nothing, as on the new-row line.
fn paint_check_cell(p: &mut dyn Painter, area: Rect, text: &str, ink: Color) {
    if text != CHECKED && text != UNCHECKED {
        return;
    }

    let square = check_square(area);
    let (x, y) = (square.x, square.y);

    p.rect(square, ink);

    if text == CHECKED {
        // A short stroke down, a long stroke up.
        for offset in 0..2 {
            p.line(
                point(x + 3, y + 6 + offset),
                point(x + 5, y + 8 + offset),
                ink,
            );
            p.line(
                point(x + 5, y + 8 + offset),
                point(x + 10, y + 3 + offset),
                ink,
            );
        }
    }
}

/// Moves and resizes a widget, leaving it alone when it is already there.
fn set_rect(widget: &mut dyn Widget, rect: Rect) {
    let (origin, bounds) = (point(rect.x, rect.y), size(rect.w, rect.h));

    if widget.get_origin() != origin {
        widget.set_origin(origin);
    }

    if widget.get_size() != bounds {
        widget.set_size(bounds);
    }
}

/// What [`DataGrid::validate`] was given.
type Rule = Box<dyn Fn(usize, usize, &str) -> std::result::Result<(), String>>;

/// A table whose cells are edited in place, with rows the user can add and delete.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::data_grid::{CellEditor, DataGrid, GridColumn};
/// use pushrod_widgets::table_view::VecTable;
///
/// let mut grid = DataGrid::new(VecTable::new([["Paper", "4"], ["Pens", "10"]]))
///     .column(GridColumn::new("Item", 140))
///     .column(GridColumn::new("Qty", 60).editor(CellEditor::Number))
///     .at(10, 10)
///     .size(220, 100);
///
/// grid.update_source(|order: &mut VecTable| order.push(["Stapler", "1"]));
///
/// assert_eq!(grid.row_count(), 3);
/// assert_eq!(grid.cell(2, 0), "Stapler");
/// ```
pub struct DataGrid {
    core: WidgetCore,
    parts: PartList,
    shared: Rc<RefCell<Shared>>,
    columns: Vec<GridColumn>,
    rule: Option<Rule>,
    deletable: bool,
    /// The cell the keyboard is on: its row, the new-row line included, and its column.
    cursor: Option<(usize, usize)>,
    /// The row a Shift extension starts from.
    anchor: Option<usize>,
    editing: Option<Edit>,
    /// Why the value in the editor was refused, while the cell is marked.
    refused: Option<String>,
    requests: Vec<Request>,
    /// The table's header cells, as of the last sync.
    headers: Vec<WidgetId>,
    /// The table's row widgets, as of the last sync.
    rows: Vec<WidgetId>,
    /// An editor that had the keyboard was closed: the grid takes the keyboard back, unless
    /// another editor opens first.
    refocus: bool,
}

impl fmt::Debug for DataGrid {
    /// Formats the grid's state; the source and the rule are not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataGrid")
            .field("core", &self.core)
            .field("columns", &self.columns)
            .field("rows", &self.row_count())
            .field("cursor", &self.cursor)
            .field("editing", &self.editing())
            .finish_non_exhaustive()
    }
}

impl DataGrid {
    /// Creates a data grid over a source, with no columns yet (add them with
    /// [`DataGrid::column`]).
    ///
    /// It is 330 by 126 pixels, the header and five rows, at the upper left-hand corner of its
    /// parent, and can take the keyboard focus.  It has no new-row line, and Delete does
    /// nothing, until [`DataGrid::new_row`] and [`DataGrid::deletable`] say so.
    ///
    /// # Arguments
    ///
    /// * `source` - The rows, and where the changes go.
    ///
    /// # Returns
    ///
    /// The new data grid.
    pub fn new(source: impl GridSource) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_SIZE.0, DEFAULT_SIZE.1));

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::ENGINE,
        );

        let mut grid = Self {
            core,
            parts: PartList::new(),
            shared: Rc::new(RefCell::new(Shared {
                source: Box::new(source),
                new_row: false,
                pending: Vec::new(),
            })),
            columns: Vec::new(),
            rule: None,
            deletable: false,
            cursor: None,
            anchor: None,
            editing: None,
            refused: None,
            requests: Vec::new(),
            headers: Vec::new(),
            rows: Vec::new(),
            refocus: false,
        };

        grid.set_behavior(Behavior::FOCUSABLE);
        grid
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  Set it before adding the data grid: rows are created for
    /// this height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Adds a column, at the right of those added before.  Add every column before adding the
    /// data grid to a window.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn column(mut self, column: GridColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Refuses the values a rule rejects, when the user edits a cell.  The rule runs after the
    /// column's editor accepted the value, and before the source is asked.
    ///
    /// # Arguments
    ///
    /// * `rule` - Given the row, the column, and the new text; returns `Ok(())` to accept it,
    ///   or why not, which [`CellRefused`] carries.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn validate<F>(mut self, rule: F) -> Self
    where
        F: Fn(usize, usize, &str) -> std::result::Result<(), String> + 'static,
    {
        self.rule = Some(Box::new(rule));
        self
    }

    /// Sets whether a `+ new row` line follows the last row.  Editing it asks the source for a
    /// new row ([`GridSource::add_row`]).
    ///
    /// # Arguments
    ///
    /// * `new_row` - `true` to show the line; `false` by default.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn new_row(mut self, new_row: bool) -> Self {
        self.set_new_row(new_row);
        self
    }

    /// Sets whether Delete deletes the selected rows, or the cursor's row when none is
    /// selected ([`GridSource::remove_rows`]).
    ///
    /// # Arguments
    ///
    /// * `deletable` - `true` to let Delete delete rows; `false` by default.
    ///
    /// # Returns
    ///
    /// The data grid, for chaining.
    #[must_use]
    pub fn deletable(mut self, deletable: bool) -> Self {
        self.deletable = deletable;
        self
    }

    /// Shows or hides the new-row line.
    fn set_new_row(&mut self, new_row: bool) {
        {
            let mut shared = self.shared.borrow_mut();

            if shared.new_row == new_row {
                return;
            }

            shared.new_row = new_row;
            shared.pending.push(ModelChange::Reset);
        }

        self.changed();
    }

    /// Returns whether the new-row line is shown.
    fn has_new_row(&self) -> bool {
        self.shared.borrow().new_row
    }

    /// Returns the columns, left to right.
    ///
    /// # Returns
    ///
    /// The columns.
    pub fn columns(&self) -> &[GridColumn] {
        &self.columns
    }

    /// Returns the number of rows in the source.
    ///
    /// # Returns
    ///
    /// The row count, without the new-row line.
    pub fn row_count(&self) -> usize {
        self.shared.borrow().source.row_count()
    }

    /// Returns the text of a cell, such as after [`CellEdited`].
    ///
    /// # Arguments
    ///
    /// * `row` - The row, as the source numbers it.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text; empty if there is no such cell.
    pub fn cell(&self, row: usize, column: usize) -> String {
        let shared = self.shared.borrow();

        if row < shared.source.row_count() {
            shared.source.cell(row, column)
        } else {
            String::new()
        }
    }

    /// Returns the cell the keyboard is on.
    ///
    /// # Returns
    ///
    /// The row and the column, or `None` before any click or key.  With a new-row line, the
    /// row may be [`DataGrid::row_count`]: the line itself.
    pub fn cursor(&self) -> Option<(usize, usize)> {
        self.cursor
    }

    /// Puts the cell cursor on a cell and scrolls it into view, ending any editing.  Nothing
    /// is posted.
    ///
    /// # Arguments
    ///
    /// * `row` - The row; the new-row line is [`DataGrid::row_count`].
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// `true` if there is such a cell.
    pub fn set_cursor(&mut self, row: usize, column: usize) -> bool {
        if row >= self.total_rows() || column >= self.columns.len() {
            return false;
        }

        self.push(Request::End);
        self.cursor = Some((row, column));
        self.anchor = Some(row);
        self.push(Request::Reveal);
        true
    }

    /// Returns the cell being edited.
    ///
    /// # Returns
    ///
    /// The row and the column, or `None` while no editor is open.
    pub fn editing(&self) -> Option<(usize, usize)> {
        self.editing.map(|edit| (edit.row, edit.column))
    }

    /// Starts editing a cell, as F2 does, once the grid is in a window.  A check box is
    /// changed at once.
    ///
    /// # Arguments
    ///
    /// * `row` - The row; the new-row line is [`DataGrid::row_count`].
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// `true` if there is such a cell and its column can be edited.
    pub fn start_editing(&mut self, row: usize, column: usize) -> bool {
        if self.columns.get(column).is_none_or(|c| c.read_only) || !self.set_cursor(row, column) {
            return false;
        }

        self.push(Request::Edit(None));
        true
    }

    /// Returns why the value in the open editor was refused.
    ///
    /// # Returns
    ///
    /// The message, while the cell is marked; `None` otherwise.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// Changes the source from code, and shows the result.  Any editing ends, without keeping
    /// its value, and nothing is posted.
    ///
    /// # Arguments
    ///
    /// * `change` - Called with the source, if it is a `T`.
    ///
    /// # Returns
    ///
    /// `true` if the source is a `T` and `change` ran.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::data_grid::DataGrid;
    /// use pushrod_widgets::table_view::VecTable;
    ///
    /// let mut grid = DataGrid::new(VecTable::new([["Paper"]]));
    ///
    /// assert!(grid.update_source(|order: &mut VecTable| order.set(0, 0, "Pens")));
    /// assert_eq!(grid.cell(0, 0), "Pens");
    /// ```
    pub fn update_source<T: GridSource>(&mut self, change: impl FnOnce(&mut T)) -> bool {
        let ran = {
            let mut shared = self.shared.borrow_mut();
            let any: &mut dyn Any = &mut *shared.source;

            any.downcast_mut::<T>().map(change).is_some()
        };

        if ran {
            self.requests
                .retain(|request| matches!(request, Request::Reveal));
            self.requests
                .insert(0, Request::Finish(Finish::Cancel, After::Stay));
            self.changed();
        }

        ran
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Queues a request for the next sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Returns a part's ID.
    fn id_of(&self, name: &str) -> Option<WidgetId> {
        self.parts.get(name)
    }

    /// Returns the number of rows the cursor can be on: the source's, and the new-row line.
    fn total_rows(&self) -> usize {
        let shared = self.shared.borrow();

        shared.source.row_count() + usize::from(shared.new_row)
    }

    /// Keeps the cursor on a cell that exists.
    fn clamp_cursor(&mut self) {
        let (rows, columns) = (self.total_rows(), self.columns.len());

        self.cursor = self
            .cursor
            .filter(|_| rows > 0 && columns > 0)
            .map(|(row, column)| (row.min(rows - 1), column.min(columns - 1)));
        self.anchor = self.anchor.filter(|&row| row < rows);
    }

    /// Makes the table read the changes to the rows now.
    fn read_rows(&self, cache: &mut WidgetCache, table: WidgetId) {
        if let Some(view) = cache.get_as_mut::<TableView>(table) {
            // Reaching for the model makes the view read its changes.
            let _ = view.model_mut::<SharedModel>();
        }

        // The table is a part of this widget, so it exists and is a composite.
        let _ = cache.arrange_parts(table);
    }

    /// Returns where the table's cells are now.
    fn view(&self, cache: &WidgetCache, table: WidgetId) -> Option<View> {
        let view = cache.get_as::<TableView>(table)?;
        // The row widgets say where the cells are across: the scroll bar takes room, and in a
        // right-to-left table it is at the left.
        let (left, width) = view
            .typed_parts()
            .rows
            .first()
            .and_then(|&row| cache.get(row))
            .map_or((FRAME as i32, 0), |row| {
                (row.get_origin().x, row.get_size().w)
            });

        Some(View {
            top: view.top_row(),
            visible: view.visible_rows(),
            row_height: view.get_row_height(),
            header: view.get_header_height(),
            left,
            width,
            widths: view.columns().iter().map(|column| column.width).collect(),
        })
    }

    /// Scrolls a row into view.
    fn reveal(&self, cache: &mut WidgetCache, table: WidgetId, row: usize) {
        if let Some(view) = cache.get_as_mut::<TableView>(table) {
            let (top, visible) = (view.top_row(), view.visible_rows());

            if row < top {
                view.scroll_to_row(row);
            } else if row >= top + visible {
                view.scroll_to_row(row + 1 - visible);
            }
        }

        let _ = cache.arrange_parts(table);
    }

    /// Puts the cursor on a cell, selecting rows from the anchor when extending and none
    /// otherwise, and scrolls the cell into view.
    fn move_to(
        &mut self,
        cache: &mut WidgetCache,
        table: WidgetId,
        row: usize,
        column: usize,
        extend: bool,
    ) {
        self.cursor = Some((row, column));

        if let Some(view) = cache.get_as_mut::<TableView>(table) {
            if extend {
                let from = self.anchor.unwrap_or(row);

                view.select_range(from.min(row)..from.max(row) + 1);
            } else {
                view.clear_selection();
            }
        }

        if !extend {
            self.anchor = Some(row);
        }

        self.reveal(cache, table, row);
    }

    /// Does one request.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        request: Request,
    ) {
        match request {
            Request::Press {
                part,
                at,
                count,
                held,
            } => self.press(cache, ctx, table, part, at, count, held),
            Request::Move(step, extend) => self.step(cache, table, step, extend),
            Request::Edit(initial) => self.begin(cache, ctx, table, initial),
            Request::Toggle => {
                if let Some((row, column)) = self.cursor
                    && row < self.row_count()
                    && self.can_check(column)
                {
                    self.toggle(cache, ctx, table, row, column);
                }
            }
            Request::Delete => self.delete(cache, ctx, table),
            Request::Finish(how, after) => {
                // The focus may have come back, or only gone to the editor's own list or
                // calendar, before this sync.
                let inside = how == Finish::Leave
                    && self
                        .editing
                        .is_some_and(|edit| self.editor_has_focus(cache, edit));

                if !inside {
                    self.finish(cache, ctx, table, how, after);
                }
            }
            Request::End => self.finish(cache, ctx, table, Finish::Leave, After::Stay),
            Request::Picked => {
                let Some(edit) = self.editing.filter(|edit| edit.kind == Kind::Choice) else {
                    return;
                };
                let chosen = self
                    .id_of(CHOICE_PART)
                    .and_then(|id| cache.get_as::<ChoiceButton>(id))
                    .and_then(ChoiceButton::selected_text);

                // Filling the list changes its selection too, to what the cell holds.
                if chosen.is_some_and(|text| text != self.cell(edit.row, edit.column)) {
                    self.finish(cache, ctx, table, Finish::Return, After::Stay);
                }
            }
            Request::Reveal => {
                if let Some((row, _)) = self.cursor {
                    self.reveal(cache, table, row);
                }
            }
        }
    }

    /// Returns whether a column is a check box column the user can change.
    fn can_check(&self, column: usize) -> bool {
        self.columns
            .get(column)
            .is_some_and(|c| c.editor == CellEditor::CheckBox && !c.read_only)
    }

    /// Handles a press on a row: it moves the cursor, and selects rows with Shift or Ctrl held,
    /// changes a check box, or (twice) starts editing.
    #[allow(clippy::too_many_arguments)]
    fn press(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        part: WidgetId,
        at: Point,
        count: u8,
        held: Held,
    ) {
        let Some(row) = cache.get_as::<TableRow>(part).and_then(TableRow::index) else {
            return;
        };
        let Some(view) = self.view(cache, table) else {
            return;
        };
        let Some(column) = view.column_at(at.x) else {
            return;
        };

        if self
            .editing
            .is_some_and(|edit| edit.row == row && edit.column == column)
        {
            return;
        }

        self.finish(cache, ctx, table, Finish::Leave, After::Stay);
        self.cursor = Some((row, column));

        match held {
            Held::Extend => {
                let from = self.anchor.unwrap_or(row);

                if let Some(view) = cache.get_as_mut::<TableView>(table) {
                    view.select_range(from.min(row)..from.max(row) + 1);
                }

                return;
            }
            Held::Toggle => {
                // The table selected the row, or took it out, itself.
                self.anchor = Some(row);
                return;
            }
            Held::Nothing => {
                // A plain press only moves the cursor.
                self.anchor = Some(row);

                if let Some(view) = cache.get_as_mut::<TableView>(table) {
                    view.clear_selection();
                }
            }
        }

        let on_box = row < self.row_count()
            && self.can_check(column)
            && view.cell_rect(row, column).is_some_and(|cell| {
                let square = check_square(cell);

                Rect::new(square.x - 2, square.y - 2, square.w + 4, square.h + 4)
                    .contains(at.x, at.y)
            });

        if on_box {
            self.toggle(cache, ctx, table, row, column);
        } else if count >= 2 {
            self.begin(cache, ctx, table, None);
        }
    }

    /// Moves the cell cursor one step.
    fn step(&mut self, cache: &mut WidgetCache, table: WidgetId, step: Step, extend: bool) {
        let (rows, columns) = (self.total_rows(), self.columns.len());

        if rows == 0 || columns == 0 {
            return;
        }

        let Some((row, column)) = self.cursor else {
            self.move_to(cache, table, 0, 0, false);
            return;
        };
        let page = self
            .view(cache, table)
            .map_or(1, |view| view.visible.saturating_sub(1).max(1));
        let (row, column) = match step {
            Step::Up => (row.saturating_sub(1), column),
            Step::Down => ((row + 1).min(rows - 1), column),
            Step::PageUp => (row.saturating_sub(page), column),
            Step::PageDown => ((row + page).min(rows - 1), column),
            Step::Left => (row, column.saturating_sub(1)),
            Step::Right => (row, (column + 1).min(columns - 1)),
            Step::Home => (row, 0),
            Step::End => (row, columns - 1),
        };

        self.move_to(cache, table, row, column, extend);
    }

    /// Moves the cell cursor where Return or Tab sends it once the editing ended.
    fn advance(&mut self, cache: &mut WidgetCache, table: WidgetId, after: After) {
        let (rows, columns) = (self.total_rows(), self.columns.len());
        let Some((row, column)) = self.cursor else {
            return;
        };
        let to = match after {
            After::Stay => return,
            After::Down if row + 1 < rows => (row + 1, column),
            After::Next if column + 1 < columns => (row, column + 1),
            // Past the last column, Tab goes on at the start of the next row.
            After::Next if row + 1 < rows => (row + 1, 0),
            After::Previous if column > 0 => (row, column - 1),
            After::Previous if row > 0 => (row - 1, columns.saturating_sub(1)),
            _ => return,
        };

        self.move_to(cache, table, to.0, to.1, false);
    }

    /// Deletes the selected rows, or the cursor's row when none is selected.
    fn delete(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, table: WidgetId) {
        if self.editing.is_some() {
            return;
        }

        let count = self.row_count();
        let mut rows: Vec<usize> = cache
            .get_as::<TableView>(table)
            .map(TableView::selected_rows)
            .unwrap_or_default();

        // The new-row line is no row of the source.
        rows.retain(|&row| row < count);

        if rows.is_empty() {
            rows.extend(self.cursor.map(|(row, _)| row).filter(|&row| row < count));
        }

        if rows.is_empty() || !self.shared.borrow_mut().source.remove_rows(&rows) {
            return;
        }

        ctx.post(
            EventTarget::ApplicationOnly,
            RowsDeleted { id: self.get_id() },
        );
        self.read_rows(cache, table);

        if let Some(view) = cache.get_as_mut::<TableView>(table) {
            view.clear_selection();
        }

        // The cursor stays where the first deleted row was.
        self.cursor = self.cursor.map(|(_, column)| (rows[0], column));
        self.clamp_cursor();
        self.anchor = self.cursor.map(|(row, _)| row);
    }

    /// Checks or clears a check box cell.
    fn toggle(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        row: usize,
        column: usize,
    ) {
        let text = if self.cell(row, column) == CHECKED {
            UNCHECKED
        } else {
            CHECKED
        };

        // A refused change is announced, and the box stays as it was.
        let _ = self.commit(cache, ctx, table, row, column, text);
    }

    /// Gives a value to the source, if the column's editor and the rule accept it, and
    /// announces the outcome.
    ///
    /// # Returns
    ///
    /// `Ok(())` if the source took the value, or why it was refused.
    fn commit(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        row: usize,
        column: usize,
        text: &str,
    ) -> std::result::Result<(), String> {
        let suits = match self.columns.get(column).map(|c| &c.editor) {
            Some(CellEditor::Number) if text.parse::<f64>().map_or(true, |n| !n.is_finite()) => {
                Err("Not a number".to_string())
            }
            Some(CellEditor::Date) if !text.is_empty() && text.parse::<Date>().is_err() => {
                Err("Not a date".to_string())
            }
            _ => Ok(()),
        };
        let result = suits
            .and_then(|()| {
                self.rule
                    .as_ref()
                    .map_or(Ok(()), |rule| rule(row, column, text))
            })
            .and_then(|()| {
                if self.shared.borrow_mut().source.set_cell(row, column, text) {
                    Ok(())
                } else {
                    Err("The value was refused".to_string())
                }
            });
        let id = self.get_id();

        match &result {
            Ok(()) => {
                ctx.post(EventTarget::ApplicationOnly, CellEdited { id, row, column });
                self.read_rows(cache, table);
            }
            Err(message) => ctx.post(
                EventTarget::ApplicationOnly,
                CellRefused {
                    id,
                    row,
                    column,
                    message: message.clone(),
                },
            ),
        }

        result
    }

    /// Starts editing the cursor's cell: adds a row first on the new-row line, changes a check
    /// box at once, and otherwise shows the column's editor over the cell, with the keyboard.
    fn begin(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        initial: Option<String>,
    ) {
        if self.editing.is_some() {
            return;
        }

        let Some((mut row, column)) = self.cursor else {
            return;
        };
        let Some(editor) = self
            .columns
            .get(column)
            .filter(|c| !c.read_only)
            .map(|c| c.editor.clone())
        else {
            return;
        };

        // Typing does not change a check box: Space does.
        if editor == CellEditor::CheckBox && initial.is_some() {
            return;
        }

        if row >= self.row_count() {
            let added = self.shared.borrow_mut().source.add_row();
            let Some(added) = added else {
                return;
            };

            ctx.post(
                EventTarget::ApplicationOnly,
                RowAdded {
                    id: self.get_id(),
                    row: added,
                },
            );
            self.read_rows(cache, table);
            row = added;
            self.move_to(cache, table, row, column, false);
        }

        let text = self.cell(row, column);
        let (kind, target) = match editor {
            CellEditor::CheckBox => {
                self.toggle(cache, ctx, table, row, column);
                return;
            }
            CellEditor::Choice(choices) => {
                let Some(choice) = self.id_of(CHOICE_PART) else {
                    return;
                };

                Self::fill_choices(cache, choice, &choices, &text);
                (Kind::Choice, choice)
            }
            CellEditor::Date => {
                let Some(date) = self.id_of(DATE_PART) else {
                    return;
                };

                if let Some(picker) = cache.get_as_mut::<DatePicker>(date) {
                    picker.set_value(text.parse().ok());
                }

                let _ = cache.arrange_parts(date);
                (
                    Kind::Date,
                    cache.part(date, DATE_FIELD_PART).unwrap_or(date),
                )
            }
            _ => {
                let Some(field) = self.id_of(EDITOR_PART) else {
                    return;
                };

                if let Some(field) = cache.get_as_mut::<TextField>(field) {
                    let shown = initial.as_deref().unwrap_or(&text);
                    let end = shown.chars().count();

                    field.set_text(shown);
                    // What the cell held is selected, to type over; what was typed is not.
                    field.select(if initial.is_some() { end..end } else { 0..end });
                }

                (Kind::Text, field)
            }
        };
        let edit = Edit {
            row,
            column,
            kind,
            target,
        };

        self.editing = Some(edit);
        self.refused = None;

        if let Some(part) = self.id_of(kind.part()).and_then(|id| cache.get_mut(id)) {
            part.set_hidden(false);
        }

        self.place_editor(cache, table, edit);
        cache.set_focus(target);

        if kind == Kind::Choice {
            // The list opens over the cell, as a press on the button would open it.
            let _ = ChoiceButton::show_list(cache, target);
        }
    }

    /// Gives the choice editor a column's choices, with the cell's text selected.
    fn fill_choices(cache: &mut WidgetCache, choice: WidgetId, choices: &[String], text: &str) {
        let old = cache
            .get_as::<ChoiceButton>(choice)
            .map_or(0, |button| button.texts().len());

        for _ in 0..old {
            let _ = ChoiceButton::remove_item(cache, choice, 0);
        }

        for item in choices {
            let _ = ChoiceButton::add_item(cache, choice, item.as_str());
        }

        if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
            button.set_selected(choices.iter().position(|item| item == text));
        }

        let _ = cache.arrange_parts(choice);
    }

    /// Returns what the open editor holds, as the cell would hold it.
    fn editor_text(&self, cache: &mut WidgetCache, edit: Edit) -> Option<String> {
        let part = self.id_of(edit.kind.part())?;

        match edit.kind {
            Kind::Text => cache
                .get_as::<TextField>(part)
                .map(|field| field.text().trim().to_string()),
            Kind::Choice => cache
                .get_as::<ChoiceButton>(part)
                .and_then(ChoiceButton::selected_text),
            Kind::Date => {
                // The picker reads what was typed when its parts are brought up to date.
                let _ = cache.arrange_parts(part);

                cache.get_as::<DatePicker>(part).map(|picker| {
                    picker
                        .get_value()
                        .map_or_else(String::new, |d| d.to_string())
                })
            }
        }
    }

    /// Returns whether the keyboard is still with the open editor: on it, or on the list or
    /// calendar it opened.
    fn editor_has_focus(&self, cache: &WidgetCache, edit: Edit) -> bool {
        let focused = cache.focused();

        if focused == Some(edit.target) {
            return true;
        }

        let Some(part) = self.id_of(edit.kind.part()) else {
            return false;
        };

        match edit.kind {
            Kind::Text => false,
            Kind::Choice => cache
                .get_as::<ChoiceButton>(part)
                .is_some_and(|button| button.is_open() || cache.is_popup_open(button.list())),
            Kind::Date => {
                let calendar = cache
                    .get_as::<DatePicker>(part)
                    .and_then(DatePicker::calendar);

                (focused.is_some() && focused == calendar)
                    || cache
                        .part(part, DATE_POPOVER_PART)
                        .is_some_and(|popover| cache.is_popup_open(popover))
            }
        }
    }

    /// Ends editing, keeping the value if the way it ends and the rules allow, and moves the
    /// cursor on.
    fn finish(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        table: WidgetId,
        how: Finish,
        after: After,
    ) {
        let Some(edit) = self.editing else {
            return;
        };
        let old = self.cell(edit.row, edit.column);
        let text = self.editor_text(cache, edit).unwrap_or_else(|| old.clone());

        if how != Finish::Cancel
            && text != old
            && let Err(message) = self.commit(cache, ctx, table, edit.row, edit.column, &text)
            && how == Finish::Return
        {
            // The editor stays open, and the cell is marked.
            self.refused = Some(message);
            return;
        }

        self.close(cache, edit);
        self.advance(cache, table, after);
    }

    /// Hides the open editor, and notes whether it had the keyboard.
    fn close(&mut self, cache: &mut WidgetCache, edit: Edit) {
        let part = self.id_of(edit.kind.part());
        let focused = cache.focused();

        self.editing = None;
        self.refused = None;

        if edit.kind != Kind::Text {
            // The list or the calendar the editor opened goes with it.
            cache.close_popups();
        }

        if focused.is_some() && (focused == Some(edit.target) || focused == part) {
            self.refocus = true;
        }

        if let Some(widget) = part.and_then(|id| cache.get_mut(id))
            && !widget.is_hidden()
        {
            widget.set_hidden(true);
        }
    }

    /// Places the open editor over its cell.  Returns `false` if the cell is out of view.
    fn place_editor(&self, cache: &mut WidgetCache, table: WidgetId, edit: Edit) -> bool {
        let Some(part) = self.id_of(edit.kind.part()) else {
            return false;
        };
        let Some(cell) = self
            .view(cache, table)
            .and_then(|view| view.cell_rect(edit.row, edit.column))
        else {
            return false;
        };
        let ring = EDITOR_RING as i32;
        let around = Rect::new(
            cell.x - ring,
            cell.y - ring,
            cell.w + 2 * EDITOR_RING,
            cell.h + 2 * EDITOR_RING,
        );
        let rect = match edit.kind {
            Kind::Text => around,
            Kind::Choice => cell,
            Kind::Date => {
                // A narrow column still shows the whole date and the button, inside the grid.
                let width = around.w.max(DATE_WIDTH);
                let limit = self.get_size().w as i32 - width as i32;

                Rect::new(around.x.min(limit).max(0), around.y, width, around.h)
            }
        };

        if let Some(widget) = cache.get_mut(part) {
            set_rect(widget, rect);
        }

        if edit.kind != Kind::Text {
            // Both are composites, which lay their own parts out for the new size.
            let _ = cache.arrange_parts(part);
        }

        true
    }

    /// Keeps the open editor over its cell, ending the editing when the cell is scrolled away,
    /// and hides the editors when nothing is being edited.
    fn follow_editor(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, table: WidgetId) {
        if let Some(edit) = self.editing {
            if !self.place_editor(cache, table, edit) {
                self.finish(cache, ctx, table, Finish::Leave, After::Stay);
            }

            return;
        }

        for name in [EDITOR_PART, CHOICE_PART, DATE_PART] {
            if let Some(widget) = self.id_of(name).and_then(|id| cache.get_mut(id))
                && !widget.is_hidden()
            {
                widget.set_hidden(true);
            }
        }
    }

    /// Shows the cell cursor: around the cursor's cell while the grid has the keyboard, and
    /// around the cell being edited while its value is refused.
    fn place_cursor(&self, cache: &mut WidgetCache, table: WidgetId) {
        let focused = cache.focused() == Some(self.get_id());
        let cell = match (self.editing, self.cursor) {
            (Some(edit), _) if self.refused.is_some() => Some((edit.row, edit.column)),
            (None, Some(cursor)) if focused => Some(cursor),
            _ => None,
        };
        let rect = cell.and_then(|(row, column)| {
            self.view(cache, table)
                .and_then(|view| view.cell_rect(row, column))
        });
        // On a selected row, which is drawn inverted, the cursor is white.
        let selected = self.editing.is_none()
            && cell.is_some_and(|(row, _)| {
                cache
                    .get_as::<TableView>(table)
                    .is_some_and(|view| view.is_selected(row))
            });
        let color = if selected { Color::WHITE } else { Color::BLACK };
        let thick = CURSOR_THICKNESS;

        for (side, id) in self.parts.list("cursor").into_iter().enumerate() {
            let Some(widget) = cache.get_mut(id) else {
                continue;
            };
            let Some(cell) = rect else {
                if !widget.is_hidden() {
                    widget.set_hidden(true);
                }

                continue;
            };
            let (right, bottom) = (
                cell.x + cell.w.saturating_sub(thick) as i32,
                cell.y + cell.h.saturating_sub(thick) as i32,
            );
            let line = match side {
                0 => Rect::new(cell.x, cell.y, cell.w, thick),
                1 => Rect::new(cell.x, bottom, cell.w, thick),
                2 => Rect::new(cell.x, cell.y, thick, cell.h),
                _ => Rect::new(right, cell.y, thick, cell.h),
            };

            set_rect(widget, line);

            if widget.get_color() != color {
                widget.set_color(color);
            }

            if widget.is_hidden() {
                widget.set_hidden(false);
            }
        }
    }

    /// Handles a key while the grid has the keyboard.
    fn key(&mut self, key: Key, shift: bool) -> Propagation {
        let request = match key {
            Key::Up => Request::Move(Step::Up, shift),
            Key::Down => Request::Move(Step::Down, shift),
            Key::PageUp => Request::Move(Step::PageUp, shift),
            Key::PageDown => Request::Move(Step::PageDown, shift),
            Key::Left => Request::Move(Step::Left, false),
            Key::Right => Request::Move(Step::Right, false),
            Key::Home => Request::Move(Step::Home, false),
            Key::End => Request::Move(Step::End, false),
            Key::F(2) => Request::Edit(None),
            Key::Char(' ') => Request::Toggle,
            Key::Delete if self.deletable => Request::Delete,
            _ => return Propagation::Continue,
        };

        self.push(request);
        Propagation::Stop
    }
}

impl Widget for DataGrid {
    /// Returns the data grid's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the data grid's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the data grid and, before the next frame, its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lets the data grid see presses on the rows, and Return, Tab, and Escape on an editor,
    /// before the parts do.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Asks for typed text, which starts editing the cell the keyboard is on.
    ///
    /// # Returns
    ///
    /// `true` while the data grid is enabled.
    fn accepts_text_input(&self) -> bool {
        self.is_enabled()
    }

    /// Lists the widget's properties: the core properties, then `new_row` and `deletable`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::bool("new_row", self.has_new_row()));
        list.push(Property::bool("deletable", self.deletable));
        list
    }

    /// Sets a property by name; `new_row`, `deletable`, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`](pushrod::error::Error::Property) for an unknown or read-only
    /// property, or a value of the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "new_row" => {
                let on = expect_bool(name, value)?;
                let changed = on != self.has_new_row();

                self.set_new_row(on);
                Ok(changed)
            }
            "deletable" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.deletable = on)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Returns where the focus outline goes: inside the frame.  The cell cursor shows which
    /// cell the keyboard is on.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` when the grid is too small for one.
    fn focus_rect(&self) -> Option<Rect> {
        paint::framed_focus_rect(self.get_size(), FRAME as u8)
    }

    /// Draws white behind the table, which draws the cells.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the data grid.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(Color::WHITE));
    }

    /// Describes the data grid for assistive technology: a group whose value is the text of
    /// the cell the keyboard is on.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let value = self
            .cursor
            .map(|(row, column)| self.cell(row, column))
            .unwrap_or_default();

        AccessInfo::of(self, Role::Group).with_value(value)
    }

    /// Takes presses on the rows and the headers, the keys while the grid has the keyboard,
    /// typing, and Return, Tab, and Escape in an editor.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, for the grid or on its way to or from a part.
    /// * `ctx` - Tells the phase, the modifier keys, and where the grid is.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the data grid used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        if let Event::Engine(engine) = event {
            // An editor that loses the keyboard keeps its value.
            if let EngineEvent::FocusChanged { old: Some(old), .. } = engine
                && self.editing.is_some_and(|edit| edit.target == *old)
            {
                self.push(Request::Finish(Finish::Leave, After::Stay));
            }

            return Propagation::Continue;
        }

        if !self.is_enabled() {
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if ctx.phase() == EventPhase::Capture && self.parts.name_of(*id).is_none() => {
                // A sort would move the row being edited: the press only ends the editing.
                if self.editing.is_some() && self.headers.contains(id) {
                    self.push(Request::End);
                    return Propagation::Stop;
                }

                // An editor's list or calendar, or the table's scroll bar, is no row.
                if !self.rows.contains(id) {
                    return Propagation::Continue;
                }

                let origin = ctx.origin();
                let modifiers = ctx.modifiers();
                let held = if modifiers.contains(Modifiers::SHIFT) {
                    Held::Extend
                } else if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
                    Held::Toggle
                } else {
                    Held::Nothing
                };

                self.push(Request::Press {
                    part: *id,
                    at: point(position.x - origin.x, position.y - origin.y),
                    count: *count,
                    held,
                });

                // The table selects the row pressed; the grid moves a cell cursor instead, and
                // leaves only a Ctrl-click to the table.
                if held == Held::Toggle {
                    Propagation::Continue
                } else {
                    Propagation::Stop
                }
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                let shift = modifiers.contains(Modifiers::SHIFT);

                if let Some(edit) = self.editing.filter(|edit| edit.target == *id) {
                    // A field would use the keys itself; a choice button passes them on.
                    let phase = if edit.kind == Kind::Choice {
                        EventPhase::Bubble
                    } else {
                        EventPhase::Capture
                    };
                    let request = match key {
                        _ if ctx.phase() != phase => return Propagation::Continue,
                        Key::Return | Key::KpEnter => Request::Finish(Finish::Return, After::Down),
                        Key::Tab if shift => Request::Finish(Finish::Return, After::Previous),
                        Key::Tab => Request::Finish(Finish::Return, After::Next),
                        Key::Escape => Request::Finish(Finish::Cancel, After::Stay),
                        _ => return Propagation::Continue,
                    };

                    self.push(request);
                    return Propagation::Stop;
                }

                if *id == me && ctx.phase() == EventPhase::Target {
                    return self.key(*key, shift);
                }

                Propagation::Continue
            }
            Event::TextEntered { id, text }
                if *id == me
                    && ctx.phase() == EventPhase::Target
                    && self.editing.is_none()
                    && !text.trim().is_empty() =>
            {
                self.push(Request::Edit(Some(text.clone())));
                Propagation::Stop
            }
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                // The cell cursor shows only while the grid has the keyboard.
                self.request_arrange_parts();
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the data grid as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the data grid as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DataGrid {
    /// Creates the table, the three editors, and the four sides of the cell cursor.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let bounds = self.get_size();
        let shared = Rc::clone(&self.shared);
        let mut table = TableView::new(SharedModel(Rc::clone(&self.shared)))
            .size(bounds.w, bounds.h)
            .selection_mode(SelectionMode::Multiple)
            .row_style(move |row| {
                let shared = shared.borrow();

                if shared.new_row && row == shared.source.row_count() {
                    RowStyle::default().with_color(NEW_ROW_COLOR)
                } else {
                    RowStyle::default()
                }
            });

        for (index, column) in self.columns.iter().enumerate() {
            table = table.column(TableColumn::new(&column.title, column.width).align(column.align));

            if column.editor == CellEditor::CheckBox {
                table = table.cell_painter(index, paint_check_cell);
            }
        }

        // The keyboard goes to the grid, which moves a cell cursor, not a row cursor.
        table.set_behavior(Behavior::empty());

        let mut editor = TextField::new();
        let mut choice = ChoiceButton::new(Vec::<String>::new());
        let mut date = DatePicker::new();

        editor.set_hidden(true);
        choice.set_hidden(true);
        date.set_hidden(true);

        parts.add(TABLE_PART, table);
        parts.add(EDITOR_PART, editor);
        parts.add(CHOICE_PART, choice);
        parts.add(DATE_PART, date);

        for side in 0..4 {
            let mut line = Panel::new();

            line.set_color(Color::BLACK);
            line.set_hidden(true);
            parts.add(format!("cursor:{side}"), line);
        }
    }

    /// Returns the data grid's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the data grid's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Fills the grid with the table.  The editors and the cell cursor are placed by
    /// [`Composite::sync_parts`].
    ///
    /// # Returns
    ///
    /// The table and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();

        self.id_of(TABLE_PART)
            .map(|id| (id, Rect::new(0, 0, bounds.w, bounds.h)))
            .into_iter()
            .collect()
    }

    /// Does what was asked since the last time, and brings the table, the editors, and the
    /// cell cursor up to date.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Posts the grid's events, and asks for the keyboard back.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(table) = self.id_of(TABLE_PART) else {
            return;
        };
        let bounds = self.get_size();

        if let Some(view) = cache.get_as_mut::<TableView>(table) {
            if view.get_size() != bounds {
                view.set_size(bounds);
            }

            if view.is_enabled() != self.is_enabled() {
                view.set_enabled(self.is_enabled());
            }

            let parts = view.typed_parts();

            self.headers = parts.headers;
            self.rows = parts.rows;
        }

        if !self.is_enabled() {
            self.requests.clear();
            self.finish(cache, ctx, table, Finish::Cancel, After::Stay);
        }

        self.read_rows(cache, table);
        self.clamp_cursor();

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, table, request);
        }

        self.clamp_cursor();
        self.follow_editor(cache, ctx, table);

        // The grid is out of the cache while its parts are brought up to date, so it asks for
        // the keyboard once it is back.
        if std::mem::take(&mut self.refocus) && self.editing.is_none() && self.is_enabled() {
            ctx.request_focus(self.get_id());
        }

        self.place_cursor(cache, table);
    }

    /// Follows the table's scrolling, the text editor losing the focus, and a choice made in
    /// the choice editor.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the work is done when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        match (event, self.parts.name_of(part)) {
            (Event::EditingFinished { .. }, Some(EDITOR_PART)) => {
                self.push(Request::Finish(Finish::Leave, After::Stay));
            }
            (Event::SelectionChanged { .. }, Some(CHOICE_PART)) => self.push(Request::Picked),
            (Event::SelectionChanged { .. } | Event::ViewportChanged { .. }, Some(TABLE_PART)) => {
                self.request_arrange_parts();
            }
            _ => {}
        }
    }
}
