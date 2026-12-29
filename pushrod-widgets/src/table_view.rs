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

//! # TableView
//!
//! A multi-column list: a header row, resizable columns, click-to-sort, per-column alignment,
//! and a [`TableModel`] that supplies the cells.  Rows are selected, scrolled, and activated just
//! as in a [`ListView`](crate::list_view::ListView), and it reuses that module's
//! [`SelectionMode`] and [`ModelChange`].
//!
//! It is a [composite](pushrod::composite): a header cell for each column, a small pool of
//! recycled row widgets, and a vertical scroll bar.  Only the rows in view are ever created, and
//! a row only fetches the cells of the columns that are in view.
//!
//! ```text
//!   TableView (composite)
//!    ├── "header:0" … "header:n"  HeaderCell  one per column; click to sort, drag the edge to resize
//!    ├── "row:0" … "row:n"        TableRow    one per visible row; rebound to the model as it scrolls
//!    └── "scroll"                 ScrollBar   shown only when the model has more rows than fit
//! ```
//!
//! * **Columns:** a [`TableColumn`] has a title, a width, an alignment, and whether a click on its
//!   header sorts.  Add and remove them with [`TableView::add_column`] and
//!   [`TableView::remove_column`]; read them with [`TableView::columns`].
//! * **Sorting:** a click on a sortable header asks the model to sort ([`TableModel::sort`]),
//!   ascending the first time and then alternating.  The view does not reorder anything itself, so
//!   a model that sorts on a server or from an index works the same as [`VecTable`].
//! * **Cell painters:** [`TableView::cell_painter`] draws a column's cells with a callback in
//!   place of their text, for a small picture such as a trend line.
//! * **Resizing:** drag the right edge of a header.  The width never goes below the column's
//!   minimum.  In outline [drawing mode](pushrod::drawing_mode) only a dotted outline of the
//!   column follows the pointer, and the column is resized once, on release.
//! * **Touch and trackpad:** a trackpad scrolls by fractions of a row, one finger dragged on a
//!   touch screen scrolls rather than selects (a tap still selects), and after a flick the rows
//!   coast and slow down ([`TableView::set_kinetic`]); never while motion is reduced.
//!
//! * **Empty state:** while the model has no rows the table shows its placeholder below the
//!   header, centered, in gray wrapped text ([`TableView::placeholder`]), or a widget of your own
//!   ([`TableView::placeholder_widget`]).  The headers stay visible.
//!
//! It emits `SelectionChanged { id }` and `Activated { id }` like a list, and
//! `ViewportChanged { id, offset }` (`offset.y` is the first visible row) when it scrolls.  It
//! also posts two custom events, delivered to the application's `on_custom` and `on_event`
//! callbacks: [`SortChanged`] when a header click sorts, and [`ColumnResized`] when a drag ends.
//! Changing the selection, the sort, or a width from code emits nothing.
//!
//! ```mermaid
//! flowchart LR
//!   M[TableModel] -- ModelChange ranges --> V[TableView]
//!   V -- rebinds only visible rows and columns --> R[row pool]
//!   H[header click] -- sort column, direction --> M
//!   H -- SortChanged --> A[application callbacks]
//!   U[click / key / wheel / edge drag] --> V
//!   V -- SelectionChanged / Activated / ColumnResized --> A
//! ```

use crate::empty_state::{self, EmptyText};
use crate::list_view::{
    DEFAULT_ROW_HEIGHT, FRAME, ModelChange, RowStyle, SelectionMode, WHEEL_ROWS,
};
use crate::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use crate::smooth_scroll::SmoothScroll;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Vector, point, size};
use pushrod::input::gestures::KineticSettings;
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{Property, core_properties, set_core_property, track};
use pushrod::registry::PropertyValue;
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use std::any::Any;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;

/// The default height of the header row, in pixels.
pub const DEFAULT_HEADER_HEIGHT: u32 = 24;

/// The default width of a column, in pixels.
pub const DEFAULT_COLUMN_WIDTH: u32 = 100;

/// The default smallest width a drag can give a column, in pixels.
pub const DEFAULT_MIN_COLUMN_WIDTH: u32 = 24;

/// How many columns a table has room for unless [`TableView::max_columns`] says otherwise.
pub const DEFAULT_MAX_COLUMNS: usize = 16;

/// How close to a header's right edge a press starts a resize, in pixels.
const GRIP_WIDTH: i32 = 5;

/// The space between a cell's edge and its text, in pixels.
const CELL_PADDING: i32 = 4;

/// The color of the lines between the cells of a row.
const GRID: Color = Color::RGB(210, 210, 210);

/// The default header background.
const HEADER_BACKGROUND: Color = Color::WHITE;

/// Where a header's title starts, in pixels from the header cell's left edge.  The divider or
/// frame just left of the cell makes this 6 pixels from the line the user sees.
const HEADER_TEXT_INSET: i32 = 5;

/// The width and height of the sort triangle, in pixels.
const SORT_TRIANGLE: i32 = 8;

/// The space between the sort triangle and the right edge of its header cell, divider included.
const SORT_TRIANGLE_MARGIN: i32 = 9;

/// A custom event posted when a header click sorts the table.  Receive it with
/// `engine.on_custom::<SortChanged, _>(..)` or `engine.on_event(..)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SortChanged {
    /// The table.
    pub id: WidgetId,
    /// The column sorted by.
    pub column: usize,
    /// `true` for ascending order.
    pub ascending: bool,
}

/// A custom event posted when the user finishes dragging a column's edge.  Receive it with
/// `engine.on_custom::<ColumnResized, _>(..)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ColumnResized {
    /// The table.
    pub id: WidgetId,
    /// The column resized.
    pub column: usize,
    /// Its new width in pixels.
    pub width: u32,
}

/// Splits the `columns` property of a table into column titles: separated by commas, trimmed,
/// with empty titles skipped.  A title therefore cannot contain a comma.
///
/// # Arguments
///
/// * `text` - The list, such as `Name, City, Email`.
///
/// # Returns
///
/// The titles, in order.
///
/// ```
/// use pushrod_widgets::table_view::column_titles;
///
/// assert_eq!(column_titles("Name, City,"), ["Name", "City"]);
/// ```
pub fn column_titles(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(String::from)
        .collect()
}

/// The data behind a [`TableView`].
///
/// The view asks for only the cells it shows, so `cell` must be cheap.  A model that changes
/// reports each change from [`TableModel::take_changes`]; the view reads them before it next
/// draws.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::table_view::TableModel;
///
/// /// A multiplication table that is never stored.
/// struct Times;
///
/// impl TableModel for Times {
///     fn row_count(&self) -> usize {
///         1_000_000
///     }
///
///     fn cell(&self, row: usize, column: usize) -> String {
///         ((row + 1) * (column + 1)).to_string()
///     }
/// }
///
/// assert_eq!(Times.cell(5, 6), "42");
/// ```
pub trait TableModel: Any {
    /// Returns the number of rows.
    ///
    /// # Returns
    ///
    /// The row count.
    fn row_count(&self) -> usize;

    /// Returns the text of one cell.
    ///
    /// # Arguments
    ///
    /// * `row` - The row, from `0` to `row_count() - 1`.
    /// * `column` - The column, as numbered in the view.
    ///
    /// # Returns
    ///
    /// The cell's text; empty if the model has nothing for that column.
    fn cell(&self, row: usize, column: usize) -> String;

    /// Sorts the rows by a column.  The view calls it when a sortable header is clicked, and
    /// clears its selection afterwards because the rows have moved.  The default does nothing.
    ///
    /// # Arguments
    ///
    /// * `column` - The column to sort by.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        let _ = (column, ascending);
    }

    /// Returns the changes since the last call, in the order they happened.  The default reports
    /// none, which suits a model that never changes.
    ///
    /// # Returns
    ///
    /// The changes.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        Vec::new()
    }
}

/// A ready-made [`TableModel`] that keeps its rows in memory and sorts them.
///
/// Sorting compares two cells as numbers when both are numbers, and otherwise as text without
/// regard to case, and is stable.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::table_view::{TableModel, VecTable};
///
/// let mut table = VecTable::new([["Report.txt", "12"], ["Notes.txt", "3"]]);
///
/// table.sort(1, true);
/// assert_eq!(table.cell(0, 0), "Notes.txt");
/// ```
#[derive(Debug, Clone, Default)]
pub struct VecTable {
    rows: Vec<Vec<String>>,
    changes: Vec<ModelChange>,
}

impl VecTable {
    /// Creates a table from rows of cells.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows, each a list of cell texts.
    ///
    /// # Returns
    ///
    /// The new model.
    pub fn new<R, C, S>(rows: R) -> Self
    where
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            rows: rows
                .into_iter()
                .map(|r| r.into_iter().map(Into::into).collect())
                .collect(),
            changes: Vec::new(),
        }
    }

    /// Adds a row at the end.
    ///
    /// # Arguments
    ///
    /// * `cells` - The cell texts.
    pub fn push<C, S>(&mut self, cells: C)
    where
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let at = self.rows.len();

        self.insert(at, cells);
    }

    /// Inserts a row.
    ///
    /// # Arguments
    ///
    /// * `index` - Where the row goes; clamped to the end.
    /// * `cells` - The cell texts.
    pub fn insert<C, S>(&mut self, index: usize, cells: C)
    where
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let index = index.min(self.rows.len());

        self.rows
            .insert(index, cells.into_iter().map(Into::into).collect());
        self.changes.push(ModelChange::Inserted(index..index + 1));
    }

    /// Removes rows.
    ///
    /// # Arguments
    ///
    /// * `range` - The rows to remove, clamped to the table.
    pub fn remove(&mut self, range: Range<usize>) {
        let end = range.end.min(self.rows.len());

        if range.start >= end {
            return;
        }

        self.rows.drain(range.start..end);
        self.changes.push(ModelChange::Removed(range.start..end));
    }

    /// Replaces one cell's text; a short row is padded with empty cells.
    ///
    /// # Arguments
    ///
    /// * `row` - The row; ignored if it is past the end.
    /// * `column` - The column.
    /// * `text` - The new text.
    pub fn set(&mut self, row: usize, column: usize, text: impl Into<String>) {
        let Some(cells) = self.rows.get_mut(row) else {
            return;
        };

        if cells.len() <= column {
            cells.resize(column + 1, String::new());
        }

        cells[column] = text.into();
        self.changes.push(ModelChange::Changed(row..row + 1));
    }

    /// Replaces every row.
    ///
    /// # Arguments
    ///
    /// * `rows` - The new rows.
    pub fn reset<R, C, S>(&mut self, rows: R)
    where
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = S>,
        S: Into<String>,
    {
        *self = Self {
            changes: vec![ModelChange::Reset],
            ..Self::new(rows)
        };
    }
}

/// Compares two cells: as numbers when both parse as numbers, else as text ignoring case.
///
/// # Arguments
///
/// * `a` - The first cell.
/// * `b` - The second cell.
///
/// # Returns
///
/// The order of `a` relative to `b`.
fn compare_cells(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

impl TableModel for VecTable {
    /// Returns the number of rows.
    ///
    /// # Returns
    ///
    /// The row count.
    fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns one cell's text.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text, or an empty string if the row or column does not exist.
    fn cell(&self, row: usize, column: usize) -> String {
        self.rows
            .get(row)
            .and_then(|cells| cells.get(column))
            .cloned()
            .unwrap_or_default()
    }

    /// Sorts the rows by a column (stable).
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    /// * `ascending` - `true` for ascending order.
    fn sort(&mut self, column: usize, ascending: bool) {
        let key = |row: &Vec<String>| row.get(column).cloned().unwrap_or_default();

        self.rows.sort_by(|a, b| {
            let order = compare_cells(&key(a), &key(b));

            if ascending { order } else { order.reverse() }
        });
    }

    /// Returns and forgets the changes made through the model's own methods.
    ///
    /// # Returns
    ///
    /// The changes.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        std::mem::take(&mut self.changes)
    }
}

/// One column of a [`TableView`]: its title and how its cells look.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::TextJustify;
/// use pushrod_widgets::table_view::TableColumn;
///
/// let size = TableColumn::new("Size", 80).align(TextJustify::Right);
///
/// assert_eq!(size.width, 80);
/// assert!(size.sortable);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TableColumn {
    /// The header text.
    pub title: String,
    /// The width in pixels.
    pub width: u32,
    /// The smallest width a drag can give the column.
    pub min_width: u32,
    /// How the column's cells and title are aligned.
    pub align: TextJustify,
    /// Whether a click on the header sorts by this column.
    pub sortable: bool,
}

impl TableColumn {
    /// Creates a left-aligned, sortable column.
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
            min_width: DEFAULT_MIN_COLUMN_WIDTH.min(width),
            align: TextJustify::Left,
            sortable: true,
        }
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

    /// Sets whether a click on the header sorts.
    ///
    /// # Arguments
    ///
    /// * `sortable` - `false` to make the header inert.
    ///
    /// # Returns
    ///
    /// The column, for chaining.
    #[must_use]
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Sets the smallest width a drag can give the column.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The width, at least `1`.
    ///
    /// # Returns
    ///
    /// The column, for chaining.
    #[must_use]
    pub fn min_width(mut self, pixels: u32) -> Self {
        self.min_width = pixels.max(1);
        self
    }
}

/// A table's parts.  Get it with [`TypedParts::typed_parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TableViewParts {
    /// The header cells (`HeaderCell`), left to right.  The first [`TableView::columns`] show
    /// columns; the rest are hidden.
    pub headers: Vec<WidgetId>,
    /// The pool of row widgets (`TableRow`), top to bottom.
    pub rows: Vec<WidgetId>,
    /// The vertical scroll bar: a `ScrollBar`.
    pub scroll: WidgetId,
}

/// Where a column is drawn, in its row's coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    x: i32,
    width: u32,
    align_index: u8,
}

/// Turns an alignment into a small number, so a [`Slot`] stays `Eq`.
///
/// # Arguments
///
/// * `align` - The alignment.
///
/// # Returns
///
/// `0` for left, `1` for center, `2` for right.
fn align_index(align: TextJustify) -> u8 {
    match align {
        TextJustify::Center => 1,
        TextJustify::Right => 2,
        _ => 0,
    }
}

/// Turns [`align_index`] back into an alignment.
///
/// # Arguments
///
/// * `index` - `0`, `1`, or `2`.
///
/// # Returns
///
/// The alignment.
fn justify_of(index: u8) -> TextJustify {
    match index {
        1 => TextJustify::Center,
        2 => TextJustify::Right,
        _ => TextJustify::Left,
    }
}

/// One column's header: its title, a triangle when the table is sorted by it, and a pressed look
/// while the mouse is down.  Restyle it like any widget with `set_style` or `set_color`.
#[derive(Debug)]
pub struct HeaderCell {
    core: WidgetCore,
    title: String,
    align: TextJustify,
    /// `Some(ascending)` while the table is sorted by this column.
    sorted: Option<bool>,
    /// The column title this cell last took from the table, so text set on the cell survives
    /// until the table's own title changes.
    bound_title: String,
    font: TextStyle,
}

impl HeaderCell {
    /// Creates an empty header cell.
    ///
    /// # Returns
    ///
    /// The new cell.
    fn new() -> Self {
        let mut core = WidgetCore::new(
            point(0, 0),
            size(DEFAULT_COLUMN_WIDTH, DEFAULT_HEADER_HEIGHT),
        );

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        Self {
            core,
            title: String::new(),
            align: TextJustify::Left,
            sorted: None,
            bound_title: String::new(),
            font: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
        }
    }

    /// Returns the text shown.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn text(&self) -> &str {
        &self.title
    }

    /// Replaces the text shown, until the table's own title for the column changes.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();

        if self.title != text {
            self.title = text;
            self.set_invalidated(true);
        }
    }

    /// Returns the sort direction shown.
    ///
    /// # Returns
    ///
    /// `Some(ascending)` if the table is sorted by this column, else `None`.
    pub fn sorted(&self) -> Option<bool> {
        self.sorted
    }

    /// Points the cell at a column, repainting only if something visible changed.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    /// * `sorted` - The sort direction if the table is sorted by this column.
    fn bind(&mut self, column: &TableColumn, sorted: Option<bool>) {
        let mut changed = false;

        if self.bound_title != column.title {
            self.bound_title = column.title.clone();
            self.title = column.title.clone();
            changed = true;
        }

        if self.align != column.align || self.sorted != sorted {
            self.align = column.align;
            self.sorted = sorted;
            changed = true;
        }

        if changed {
            self.set_invalidated(true);
        }
    }
}

impl Widget for HeaderCell {
    /// Returns the cell's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the cell's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the header: white with black text, inverted while pressed, a black line on its
    /// right edge and bottom, and a filled triangle at the right when the table is sorted by it
    /// (pointing up for ascending, down for descending).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the cell.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let (background, foreground) = paint::pressed_colors(
            self.state().contains(VisualState::PRESSED),
            style.background.unwrap_or(HEADER_BACKGROUND),
            style.foreground.unwrap_or(self.font.font_color),
        );
        let mut font = style.font.clone().unwrap_or_else(|| self.font.clone());
        let right = bounds.w as i32 - 1;
        let bottom = bounds.h as i32 - 1;
        let triangle_x = bounds.w as i32 - SORT_TRIANGLE_MARGIN - SORT_TRIANGLE;
        // The title stops short of the triangle, or of the cell's padding without one.
        let text_end = match self.sorted {
            Some(_) => triangle_x - CELL_PADDING,
            None => bounds.w as i32 - CELL_PADDING,
        };

        font.justification = self.align;
        paint::fill(p, background);
        paint::text(
            p,
            Rect::new(
                HEADER_TEXT_INSET,
                0,
                (text_end - HEADER_TEXT_INSET).max(0) as u32,
                bounds.h,
            ),
            &font,
            foreground,
            &self.title,
            Truncate::End,
        );

        p.line(point(right, 0), point(right, bottom), Color::BLACK);
        p.line(point(0, bottom), point(right, bottom), Color::BLACK);

        if let Some(ascending) = self.sorted {
            let top = (bounds.h as i32 - SORT_TRIANGLE) / 2;

            paint_sort_triangle(p, point(triangle_x, top), ascending, foreground);
        }
    }

    /// Shows the column-resize pointer over the header's right edge, where a press starts a
    /// resize, and the parent's shape elsewhere.
    ///
    /// # Arguments
    ///
    /// * `point` - The pointer position, in the cell's own coordinates.
    ///
    /// # Returns
    ///
    /// [`PointerShape::ColumnResize`] within the grip, else `None`.
    fn pointer_shape(&self, point: Point) -> Option<PointerShape> {
        (point.x >= self.get_size().w as i32 - GRIP_WIDTH).then_some(PointerShape::ColumnResize)
    }
}

/// Fills the 8 by 8 pixel triangle that marks the sorted column.
///
/// # Arguments
///
/// * `p` - The painter, targeting the header cell.
/// * `corner` - The upper left-hand corner of the triangle's 8 by 8 box.
/// * `up` - `true` to point up (ascending), `false` to point down (descending).
/// * `color` - The fill color.
fn paint_sort_triangle(p: &mut dyn Painter, corner: Point, up: bool, color: Color) {
    for row in 0..SORT_TRIANGLE {
        // Rows narrow by a pixel on each side every second row, from the base to the tip.
        let inset = row / 2;
        let y = if up {
            corner.y + SORT_TRIANGLE - 1 - row
        } else {
            corner.y + row
        };

        p.fill_rect(
            Rect::new(corner.x + inset, y, (SORT_TRIANGLE - 2 * inset) as u32, 1),
            color,
        );
    }
}

/// A callback that draws a cell in place of its text.  The bounds let a [`TableRow`] keep the
/// auto traits it has always had.
type CellPaintFn =
    dyn Fn(&mut dyn Painter, Rect, &str, Color) + Send + Sync + UnwindSafe + RefUnwindSafe;

/// One column's cell painter, shared by the table and its rows.
#[derive(Clone)]
struct CellPainter {
    column: usize,
    paint: Arc<CellPaintFn>,
}

impl fmt::Debug for CellPainter {
    /// Writes the column; the callback itself has nothing to show.
    ///
    /// # Arguments
    ///
    /// * `f` - Where to write.
    ///
    /// # Returns
    ///
    /// The result of writing.
    ///
    /// # Errors
    ///
    /// Returns an error if `f` does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellPainter")
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

/// One recycled row: a rectangle of cells that the table rebinds as it scrolls.
#[derive(Debug)]
pub struct TableRow {
    core: WidgetCore,
    cells: Vec<String>,
    slots: Vec<Slot>,
    index: Option<usize>,
    selected: bool,
    cursor: bool,
    font: TextStyle,
    row_color: Option<Color>,
    row_background: Option<Color>,
    painters: Vec<CellPainter>,
}

impl TableRow {
    /// Creates an empty row.
    ///
    /// # Returns
    ///
    /// The new row.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(100, DEFAULT_ROW_HEIGHT));

        core.set_event_mask(EventMask::POINTER_BUTTONS);

        Self {
            core,
            cells: Vec::new(),
            slots: Vec::new(),
            index: None,
            selected: false,
            cursor: false,
            font: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
            row_color: None,
            row_background: None,
            painters: Vec::new(),
        }
    }

    /// Returns the model row this widget shows.
    ///
    /// # Returns
    ///
    /// The row index, or `None` while the widget is not showing a row.
    pub fn index(&self) -> Option<usize> {
        self.index
    }

    /// Returns the text of a cell shown.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The text, or `None` if the column is not shown (it is past the right edge).
    pub fn cell(&self, column: usize) -> Option<&str> {
        self.cells.get(column).map(String::as_str)
    }

    /// Returns how many cells the row holds text for: the columns that start inside the table.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Returns whether the row is selected.
    ///
    /// # Returns
    ///
    /// `true` if it is drawn selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Points the row at a model row, repainting only if something visible changed.
    ///
    /// # Arguments
    ///
    /// * `index` - The model row.
    /// * `cells` - The text of each column in view.
    /// * `slots` - Where each of those columns is.
    /// * `selected` - Whether the row is selected.
    /// * `cursor` - Whether it has the keyboard cursor.
    /// * `style` - The row's own style.
    fn bind(
        &mut self,
        index: usize,
        cells: Vec<String>,
        slots: Vec<Slot>,
        selected: bool,
        cursor: bool,
        style: &RowStyle,
    ) {
        let font = style.font.clone().unwrap_or_default();
        let changed = self.index != Some(index)
            || self.cells != cells
            || self.slots != slots
            || self.selected != selected
            || self.cursor != cursor
            || self.row_color != style.color
            || self.row_background != style.background
            || self.font.font != font;

        self.index = Some(index);
        self.cells = cells;
        self.slots = slots;
        self.selected = selected;
        self.cursor = cursor;
        self.row_color = style.color;
        self.row_background = style.background;
        self.font.font = font;

        if changed {
            self.set_invalidated(true);
        }
    }

    /// Takes the table's cell painters, repainting if they moved to other columns.
    ///
    /// # Arguments
    ///
    /// * `painters` - The table's painters.
    fn set_painters(&mut self, painters: &[CellPainter]) {
        let columns = painters.iter().map(|c| c.column);

        if !self.painters.iter().map(|c| c.column).eq(columns) {
            self.painters = painters.to_vec();
            self.set_invalidated(true);
        }
    }

    /// Detaches the row from the model (it is hidden).
    fn unbind(&mut self) {
        if self.index.take().is_some() {
            self.cells.clear();
            self.slots.clear();
            self.selected = false;
            self.cursor = false;
            self.set_invalidated(true);
        }
    }
}

impl Widget for TableRow {
    /// Returns the row's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the row's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the row: white with black text and light lines between columns, inverted when
    /// selected, with a gray inner border on the keyboard cursor.  Colors set with `set_style`,
    /// or by a `row_style` callback, replace the defaults for an unselected row.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the row.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let (background, foreground) = if self.selected {
            (Color::BLACK, Color::WHITE)
        } else {
            (
                style
                    .background
                    .or(self.row_background)
                    .unwrap_or(Color::WHITE),
                style
                    .foreground
                    .or(self.row_color)
                    .unwrap_or(self.font.font_color),
            )
        };
        let font = style.font.as_ref().unwrap_or(&self.font);

        paint::fill(p, background);

        for (column, (slot, text)) in self.slots.iter().zip(&self.cells).enumerate() {
            let right = slot.x + slot.width as i32 - 1;
            let area = Rect::new(
                slot.x + CELL_PADDING,
                0,
                slot.width.saturating_sub(CELL_PADDING as u32 * 2),
                bounds.h,
            );

            if let Some(painter) = self.painters.iter().find(|c| c.column == column) {
                p.clip(Some(area));
                (painter.paint)(p, area, text, foreground);
                p.clip(None);
            } else {
                let mut cell_font = font.clone();

                cell_font.justification = justify_of(slot.align_index);
                paint::text(p, area, &cell_font, foreground, text, Truncate::End);
            }

            if !self.selected {
                p.line(point(right, 0), point(right, bounds.h as i32 - 1), GRID);
            }
        }

        if self.cursor {
            let ring = if self.selected {
                Color::WHITE
            } else {
                Color::RGB(128, 128, 128)
            };

            paint::border(p, bounds, ring, 1);
        }
    }
}

/// A header drag in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    column: usize,
    start_x: i32,
    start_width: u32,
    /// Whether the drag is in outline mode, as the drawing mode was at the press.
    outline: bool,
    /// The width the column would have now, in outline mode.
    wanted: u32,
}

/// A multi-column table of rows from a [`TableModel`].
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::TextJustify;
/// use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
///
/// let table = TableView::new(VecTable::new([["Report.txt", "12"], ["Notes.txt", "3"]]))
///     .at(10, 10)
///     .size(240, 120)
///     .column(TableColumn::new("Name", 150))
///     .column(TableColumn::new("Size", 70).align(TextJustify::Right));
///
/// assert_eq!(table.columns().len(), 2);
/// assert_eq!(table.sorted_by(), None);
/// ```
pub struct TableView {
    core: WidgetCore,
    parts: PartList,
    model: Box<dyn TableModel>,
    columns: Vec<TableColumn>,
    row_style: Option<Box<dyn Fn(usize) -> RowStyle>>,
    painters: Vec<CellPainter>,
    mode: SelectionMode,
    row_height: u32,
    header_height: u32,
    /// The number of row widgets the pool was built with.
    pool: usize,
    /// The number of header cells the pool was built with.
    header_pool: usize,
    /// The row count as of the last sync.
    len: usize,
    /// The first visible row.
    top: usize,
    /// The row that has the keyboard cursor.
    cursor: Option<usize>,
    /// The row a Shift extension starts from.
    anchor: Option<usize>,
    selected: BTreeSet<usize>,
    /// The selection changed in a way the application has not been told about.
    selection_unreported: bool,
    scroll_moved: bool,
    reported_top: usize,
    /// The model was reached through `model_mut`, so it may have changes to read.
    model_touched: bool,
    /// `Some((column, ascending))` while the table is sorted.
    sort: Option<(usize, bool)>,
    drag: Option<Drag>,
    /// Fractional and kinetic scrolling, in rows.
    smooth: SmoothScroll,
    /// The text shown while the model has no rows.
    placeholder: Option<String>,
    /// A widget shown instead of the text, until the table is built.
    placeholder_widget: Option<Box<dyn Widget>>,
}

impl fmt::Debug for TableView {
    /// Formats the table's state; the model and the style callback are not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TableView")
            .field("core", &self.core)
            .field("columns", &self.columns)
            .field("rows", &self.len)
            .field("top", &self.top)
            .field("mode", &self.mode)
            .field("selected", &self.selected)
            .field("sort", &self.sort)
            .finish_non_exhaustive()
    }
}

impl Widget for TableView {
    /// Returns the table's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the table's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the table view as [`Persist`], so its column widths and sort is remembered.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    /// Returns the table view as a mutable [`Persist`].
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }

    /// The widget's background does not invert while pressed, so the outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then `columns` (the titles, separated
    /// by commas), `row_height`, `header_height`, and `placeholder`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let titles: Vec<&str> = self.columns.iter().map(|c| c.title.as_str()).collect();

        list.push(Property::text("columns", titles.join(", ")));
        list.push(Property::int("row_height", i64::from(self.row_height)));
        list.push(Property::int(
            "header_height",
            i64::from(self.header_height),
        ));
        list.push(Property::text(
            "placeholder",
            self.placeholder.clone().unwrap_or_default(),
        ));
        list
    }

    /// Sets a property by name; `columns`, `row_height`, `header_height`, `placeholder`, or else a core
    /// property.
    /// Setting `columns` (see [`column_titles`]) replaces every column whose title differs: a
    /// column keeps its width and alignment while its place in the list stays.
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
        match (name, value) {
            ("columns", PropertyValue::Text(text)) => Ok(self.set_column_titles(text)),
            ("row_height", PropertyValue::Int(n)) if (1..=i64::from(u16::MAX)).contains(n) => {
                track(self, |w| w.set_row_height(*n as u32))
            }
            ("header_height", PropertyValue::Int(n)) if (1..=i64::from(u16::MAX)).contains(n) => {
                track(self, |w| w.set_header_height(*n as u32))
            }
            ("placeholder", PropertyValue::Text(text)) => {
                let text = (!text.is_empty()).then(|| text.clone());

                track(self, |w| w.set_placeholder(text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Fills the background white behind the rows and the header, draws the line under the
    /// header, and draws the outline.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the table.
    fn paint(&self, p: &mut dyn Painter) {
        let size = self.get_size();

        paint::fill(p, self.style().background.unwrap_or(Color::WHITE));
        // The header stays white beside the last column, even on a restyled table.
        p.fill_rect(
            Rect::new(
                FRAME as i32,
                FRAME as i32,
                size.w.saturating_sub(2 * FRAME),
                self.header_height,
            ),
            HEADER_BACKGROUND,
        );

        // The last pixel row of the header, which starts inside the frame.
        let bottom = (FRAME + self.header_height) as i32 - 1;

        p.line(
            point(0, bottom),
            point(size.w as i32 - 1, bottom),
            Color::BLACK,
        );
        paint::border(p, size, Color::BLACK, 1);
    }

    /// Describes the table for assistive technology: a group whose value is the selected rows,
    /// each as its cells joined by commas.
    ///
    /// # Returns
    ///
    /// The role, name, value, and actions.
    fn accessibility(&self) -> AccessInfo {
        let value = self
            .selected
            .iter()
            .map(|&row| {
                (0..self.columns.len())
                    .map(|c| self.model.cell(row, c))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .collect::<Vec<_>>()
            .join("; ");

        AccessInfo::of(self, Role::Group)
            .with_value(value)
            .with_actions(AccessActions::FOCUS)
    }

    /// Handles clicks on headers and rows, a drag on a header's edge, the wheel, keys, and focus
    /// changes.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, from the table or bubbling up from a part.
    /// * `ctx` - The context used to emit events and read the modifier keys.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the table handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if ctx.phase() == EventPhase::Bubble || *id == self.get_id() => {
                if let Some(column) = self.header_for_part(*id) {
                    // Columns are measured from where the first one starts.
                    let x = position.x - ctx.origin().x - self.content_left();

                    self.press_header(column, x, position.x, ctx);

                    return Propagation::Stop;
                }

                let Some(row) = self.row_for_part(*id) else {
                    return Propagation::Continue;
                };
                let before = self.selected.clone();

                self.click_row(row, ctx.modifiers());
                self.report(&before, ctx);

                if *count >= 2 {
                    ctx.emit(Event::Activated { id: self.get_id() });
                }

                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                if let Some(mut drag) = self.drag {
                    let wanted = i64::from(drag.start_width) + i64::from(position.x - drag.start_x);
                    let wanted = wanted.clamp(0, i64::from(u32::MAX)) as u32;

                    if drag.outline {
                        drag.wanted = wanted.max(self.columns[drag.column].min_width);
                        self.drag = Some(drag);

                        if let Some(bounds) = self.column_outline(drag, ctx) {
                            ctx.show_drag_outline(bounds);
                        }
                    } else {
                        self.apply_width(drag.column, wanted);
                    }
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                let drag = self.drag.take();

                // Outline mode: the one real resize happens now.
                if let Some(drag) = drag.filter(|drag| drag.outline) {
                    self.apply_width(drag.column, drag.wanted);
                }

                if let Some(drag) = drag
                    && let Some(column) = self.columns.get(drag.column)
                    && column.width != drag.start_width
                {
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        ColumnResized {
                            id: self.get_id(),
                            column: drag.column,
                            width: column.width,
                        },
                    );
                }

                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                let rows = -precise.y * WHEEL_ROWS as f32;

                if !self.can_scroll(rows) {
                    return Propagation::Continue;
                }

                self.smooth
                    .scrolled(Vector::new(0.0, rows * self.row_height as f32));
                self.scroll_rows(rows, ctx);
                self.smooth.keep_ticking(ctx);
                Propagation::Stop
            }
            Event::Touch { .. } | Event::Tick { .. } => {
                let mut propagation = Propagation::Continue;

                if let Some(pixels) = self.smooth.motion(event, ctx) {
                    let rows = pixels.y / self.row_height.max(1) as f32;

                    if !self.can_scroll(rows) {
                        self.smooth.stop();
                    } else {
                        self.scroll_rows(rows, ctx);
                        propagation = Propagation::Stop;
                    }
                }

                self.smooth.keep_ticking(ctx);
                propagation
            }
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.request_arrange_parts();
                Propagation::Continue
            }
            Event::KeyPressed { key, modifiers, .. } if ctx.phase() == EventPhase::Target => {
                self.handle_key(*key, *modifiers, ctx)
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the table as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the table as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for TableView {
    /// Creates the header cells, then the row pool, then the scroll bar (so it is drawn over the
    /// rows).
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for i in 0..self.header_pool {
            parts.add(format!("header:{i}"), HeaderCell::new());
        }

        for i in 0..self.pool {
            let mut row = TableRow::new();

            row.painters.clone_from(&self.painters);
            parts.add(format!("row:{i}"), row);
        }

        parts.add("scroll", ScrollBar::vertical());

        // Last, so it is drawn over the (hidden) rows; shown only while the model is empty.
        let mut empty = match self.placeholder_widget.take() {
            Some(widget) => widget,
            None => Box::new(EmptyText::new()),
        };

        empty.set_hidden(true);
        parts.add_boxed(empty_state::PART, empty);
    }

    /// Returns the table's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the table's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Reads model changes, follows the scroll bar, and rebinds the header cells and the row pool
    /// to the columns and rows now in view; emits `SelectionChanged` if a model change altered the
    /// selection and `ViewportChanged` if the first visible row moved.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Queues the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if self.parts.is_empty() {
            return;
        }

        let before = self.selected.clone();

        self.model_touched = false;

        for change in self.model.take_changes() {
            self.apply_change(change);
        }

        self.len = self.model.row_count();
        self.selected.retain(|&i| i < self.len);
        self.cursor = self.cursor.filter(|&i| i < self.len);
        self.anchor = self.anchor.filter(|&i| i < self.len);

        let parts = self.typed_parts();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(parts.scroll)
        {
            let max = self.max_top();

            self.top = (bar.get_value() * max as f64).round() as usize;
        }

        self.top = self.top.min(self.max_top());

        let slots = self.slots();

        for (i, &id) in parts.headers.iter().enumerate() {
            let shown = i < slots.len();

            if let Some(cell) = cache.get_as_mut::<HeaderCell>(id)
                && let Some(column) = self.columns.get(i)
            {
                cell.bind(
                    column,
                    self.sort.filter(|&(c, _)| c == i).map(|(_, asc)| asc),
                );
            }

            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() == shown
            {
                widget.set_hidden(!shown);
            }
        }

        let focused = cache.focused() == Some(self.get_id());
        let visible = self.visible_rows();
        let shown = self.len.saturating_sub(self.top).min(visible);

        for (slot, &id) in parts.rows.iter().enumerate() {
            let Some(row) = cache.get_as_mut::<TableRow>(id) else {
                continue;
            };

            row.set_painters(&self.painters);

            if slot < shown {
                let index = self.top + slot;
                let style = self
                    .row_style
                    .as_ref()
                    .map(|f| f(index))
                    .unwrap_or_default();
                let cells = (0..slots.len())
                    .map(|c| self.model.cell(index, c))
                    .collect();

                row.bind(
                    index,
                    cells,
                    slots.clone(),
                    self.selected.contains(&index),
                    focused && self.cursor == Some(index),
                    &style,
                );
            } else {
                row.unbind();
            }

            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() != (slot >= shown)
            {
                widget.set_hidden(slot >= shown);
            }
        }

        self.update_scroll_bar(cache, parts.scroll);
        empty_state::sync(
            cache,
            self.parts.get(empty_state::PART),
            self.len == 0,
            self.placeholder.as_deref(),
        );

        let unreported = std::mem::take(&mut self.selection_unreported);

        if self.selected != before || unreported {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }

        if self.reported_top != self.top {
            self.reported_top = self.top;
            ctx.emit(Event::ViewportChanged {
                id: self.get_id(),
                offset: point(0, self.top as i32),
            });
        }
    }

    /// Places the header cells across the top inside the one-pixel frame, the rows below them one
    /// `row_height` apart, and the scroll bar along the whole right edge, beside the header too,
    /// sharing the frame's top, right, and bottom edges, when the model has more rows than fit.
    /// Right to left, the scroll bar runs along the left edge and the columns start beside it;
    /// the columns keep their order.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();
        let width = self.content_width();
        let mut placed = Vec::with_capacity(self.pool + self.header_pool + 1);

        let left = self.content_left();

        for (id, slot) in self.parts.list("header").into_iter().zip(self.slots()) {
            placed.push((
                id,
                Rect::new(left + slot.x, FRAME as i32, slot.width, self.header_height),
            ));
        }

        for (i, id) in self.parts.list("row").into_iter().enumerate() {
            placed.push((
                id,
                Rect::new(
                    left,
                    (FRAME + self.header_height + i as u32 * self.row_height) as i32,
                    width,
                    self.row_height,
                ),
            ));
        }

        if let Some(id) = self.parts.get("scroll") {
            // Right to left, the scroll bar runs along the left edge.
            let x = if self.is_rtl() {
                0
            } else {
                frame.w.saturating_sub(DEFAULT_THICKNESS) as i32
            };

            placed.push((id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h)));
        }

        if let Some(id) = self.parts.get(empty_state::PART) {
            let top = FRAME + self.header_height;

            placed.push((
                id,
                Rect::new(left, top as i32, width, frame.h.saturating_sub(top + FRAME)),
            ));
        }

        placed
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.name_of(part) == Some("scroll")
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }
}

impl TypedParts for TableView {
    type Parts = TableViewParts;

    /// Returns the table's parts by role.
    ///
    /// # Returns
    ///
    /// The header, row, and scroll bar IDs; before the table is added to a `WidgetCache` the
    /// header and row lists are empty and the scroll bar is the table's own ID.
    fn typed_parts(&self) -> TableViewParts {
        TableViewParts {
            headers: self.parts.list("header"),
            rows: self.parts.list("row"),
            scroll: self.parts.get("scroll").unwrap_or(self.get_id()),
        }
    }
}

impl TableView {
    /// Creates a table of the rows in a model, with no columns yet (add them with
    /// [`TableView::column`]).
    ///
    /// It is 300 by 200 pixels at the upper left-hand corner of its parent, with a 22-pixel
    /// header, 20-pixel rows and single selection, and can take the keyboard focus.  The row
    /// pool holds enough rows to fill the height it has when it is added; reserve more with
    /// [`TableView::max_visible_rows`] before making the table taller.
    ///
    /// # Arguments
    ///
    /// * `model` - The rows.
    ///
    /// # Returns
    ///
    /// The new `TableView`.
    pub fn new(model: impl TableModel) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(300, 200));

        // Touches and ticks: one finger drags the rows on a touch screen, and they coast
        // after a flick.
        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::TOUCH
                | EventMask::TIMER
                | EventMask::KEYBOARD
                | EventMask::FOCUS,
        );

        let len = model.row_count();
        let mut table = Self {
            core,
            parts: PartList::new(),
            model: Box::new(model),
            columns: Vec::new(),
            row_style: None,
            painters: Vec::new(),
            mode: SelectionMode::Single,
            row_height: DEFAULT_ROW_HEIGHT,
            header_height: DEFAULT_HEADER_HEIGHT,
            pool: 0,
            header_pool: DEFAULT_MAX_COLUMNS,
            len,
            top: 0,
            cursor: None,
            anchor: None,
            selected: BTreeSet::new(),
            selection_unreported: false,
            scroll_moved: false,
            reported_top: 0,
            model_touched: false,
            sort: None,
            drag: None,
            smooth: SmoothScroll::default(),
            placeholder: None,
            placeholder_widget: None,
        };

        table.set_behavior(Behavior::FOCUSABLE);
        table.pool = table.fit_rows(200);
        table
    }

    /// Returns how many rows of the current row height fit below the header and inside the
    /// frame of a table of a height.
    ///
    /// # Arguments
    ///
    /// * `height` - The table's height in pixels.
    ///
    /// # Returns
    ///
    /// The number of whole rows, at least `1`.
    fn fit_rows(&self, height: u32) -> usize {
        let rows = height.saturating_sub(self.header_height + 2 * FRAME);

        ((rows / self.row_height.max(1)) as usize).max(1)
    }

    /// Sets whether the table view's column widths and sort is remembered between launches (on by default, for a
    /// named table view); see [`Widget::set_persist`].
    ///
    /// # Arguments
    ///
    /// * `persist` - `false` to opt out.
    ///
    /// # Returns
    ///
    /// The table view, for chaining.
    #[must_use]
    pub fn persist(mut self, persist: bool) -> Self {
        self.set_persist(persist);
        self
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
    /// The table, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, and grows the row pool to fill the height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self.pool = self.fit_rows(height);
        self
    }

    /// Adds a column (before the table is added to a window; use [`TableView::add_column`]
    /// afterwards).  The table makes room for it if it is past [`TableView::max_columns`].
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn column(mut self, column: TableColumn) -> Self {
        self.columns.push(column);
        self.header_pool = self.header_pool.max(self.columns.len());
        self
    }

    /// Reserves header cells for `columns` columns, so [`TableView::add_column`] can add that
    /// many later.
    ///
    /// # Arguments
    ///
    /// * `columns` - The most columns the table will have; at least the number it has now.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn max_columns(mut self, columns: usize) -> Self {
        self.header_pool = columns.max(self.columns.len());
        self
    }

    /// Sets how rows are selected.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the height of each row.  Call it before [`TableView::size`] so the pool is sized for
    /// it.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn row_height(mut self, pixels: u32) -> Self {
        self.row_height = pixels.max(1);
        self.pool = self.fit_rows(self.get_size().h);
        self
    }

    /// Sets the height of the header row.  Call it before [`TableView::size`] so the pool is
    /// sized for it.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn header_height(mut self, pixels: u32) -> Self {
        self.header_height = pixels.max(1);
        self.pool = self.fit_rows(self.get_size().h);
        self
    }

    /// Reserves a row pool large enough for `rows` visible rows, so the table can be resized
    /// taller later without losing rows.
    ///
    /// # Arguments
    ///
    /// * `rows` - The most rows that will be visible.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn max_visible_rows(mut self, rows: usize) -> Self {
        self.pool = self.pool.max(rows);
        self
    }

    /// Sets a callback that styles each row from the model: its font, text color, and
    /// background.  It runs when a row is bound to the model, never for rows out of view.
    ///
    /// # Arguments
    ///
    /// * `style` - Called with the model row; returns that row's [`RowStyle`].
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn row_style(mut self, style: impl Fn(usize) -> RowStyle + 'static) -> Self {
        self.row_style = Some(Box::new(style));
        self
    }

    /// Draws a column's cells with a callback in place of their text, for a small picture such
    /// as a trend line or a meter.  The model still supplies each cell's text, which the callback
    /// reads its data from and which a screen reader hears.  Sorting still compares that text, so
    /// make the column not [`sortable`](TableColumn::sortable) when the text has no useful order.
    ///
    /// Call it before the table is added to the engine; a second call for the same column
    /// replaces the first.
    ///
    /// # Arguments
    ///
    /// * `column` - The column, as numbered in the view and the model.
    /// * `painter` - Draws one cell.  It is given the painter (clipped to the cell), the area
    ///   inside the cell's padding in the row's coordinates, the cell's text, and the color to
    ///   draw in, which is white while the row is selected.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::geometry::Rect;
    /// use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
    ///
    /// let table = TableView::new(VecTable::new([["Disk", "40"]]))
    ///     .column(TableColumn::new("Name", 100))
    ///     .column(TableColumn::new("Used", 120))
    ///     .cell_painter(1, |p, area, text, ink| {
    ///         let percent = text.parse::<u32>().unwrap_or(0).min(100);
    ///         let bar = Rect::new(area.x, area.y + 6, area.w * percent / 100, 8);
    ///
    ///         p.fill_rect(bar, ink);
    ///     });
    /// ```
    #[must_use]
    pub fn cell_painter(
        mut self,
        column: usize,
        painter: impl Fn(&mut dyn Painter, Rect, &str, Color)
        + Send
        + Sync
        + UnwindSafe
        + RefUnwindSafe
        + 'static,
    ) -> Self {
        self.painters.retain(|c| c.column != column);
        self.painters.push(CellPainter {
            column,
            paint: Arc::new(painter),
        });
        self
    }

    /// Returns the columns, left to right.
    ///
    /// # Returns
    ///
    /// The columns.
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// Adds a column at the right.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// `true` if it was added, `false` if every header cell is in use (see
    /// [`TableView::max_columns`]).
    pub fn add_column(&mut self, column: TableColumn) -> bool {
        if self.columns.len() >= self.header_pool {
            return false;
        }

        self.columns.push(column);
        self.request_arrange_parts();

        true
    }

    /// Removes a column.  If the table was sorted by it the sort is forgotten (the rows stay in
    /// the order they are in), and if it was sorted by a later column that column's number moves
    /// down by one.  A [`cell_painter`](TableView::cell_painter) likewise goes with its column:
    /// it is dropped with a removed column and moves down with a later one.
    ///
    /// # Arguments
    ///
    /// * `index` - The column.
    ///
    /// # Returns
    ///
    /// The column removed, or `None` if there is no such column.
    pub fn remove_column(&mut self, index: usize) -> Option<TableColumn> {
        if index >= self.columns.len() {
            return None;
        }

        let removed = self.columns.remove(index);

        self.sort = match self.sort {
            Some((c, _)) if c == index => None,
            Some((c, asc)) if c > index => Some((c - 1, asc)),
            other => other,
        };
        self.painters.retain(|c| c.column != index);

        for painter in &mut self.painters {
            if painter.column > index {
                painter.column -= 1;
            }
        }

        self.request_arrange_parts();

        Some(removed)
    }

    /// Changes a column's title.
    ///
    /// # Arguments
    ///
    /// * `index` - The column; ignored if there is none.
    /// * `title` - The new header text.
    pub fn set_column_title(&mut self, index: usize, title: impl Into<String>) {
        if let Some(column) = self.columns.get_mut(index) {
            column.title = title.into();
            self.request_arrange_parts();
        }
    }

    /// Changes a column's width (at least its minimum).  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `index` - The column; ignored if there is none.
    /// * `width` - The width in pixels.
    pub fn set_column_width(&mut self, index: usize, width: u32) {
        self.apply_width(index, width);
    }

    /// Makes the columns carry the titles in a comma-separated list, adding columns of
    /// [`DEFAULT_COLUMN_WIDTH`] and removing those past the end of the list.
    ///
    /// # Arguments
    ///
    /// * `text` - The titles, as [`column_titles`] reads them.
    ///
    /// # Returns
    ///
    /// `true` if anything changed.
    fn set_column_titles(&mut self, text: &str) -> bool {
        let titles = column_titles(text);
        let mut changed = false;

        while self.columns.len() > titles.len() {
            changed |= self.remove_column(self.columns.len() - 1).is_some();
        }

        for (index, title) in titles.into_iter().enumerate() {
            match self.columns.get(index) {
                Some(column) if column.title == title => {}
                Some(_) => {
                    self.set_column_title(index, title);
                    changed = true;
                }
                None => changed |= self.add_column(TableColumn::new(title, DEFAULT_COLUMN_WIDTH)),
            }
        }

        changed
    }

    /// Returns the column the table is sorted by, and the direction.
    ///
    /// # Returns
    ///
    /// `Some((column, ascending))`, or `None` before any sort.
    pub fn sorted_by(&self) -> Option<(usize, bool)> {
        self.sort
    }

    /// Sorts the model by a column, as a header click would, without posting
    /// [`SortChanged`].  The selection is cleared because the rows move.
    ///
    /// # Arguments
    ///
    /// * `column` - The column; ignored if there is none.
    /// * `ascending` - `true` for ascending order.
    pub fn sort_by(&mut self, column: usize, ascending: bool) {
        if column >= self.columns.len() {
            return;
        }

        self.model.sort(column, ascending);
        self.sort = Some((column, ascending));

        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
        self.request_arrange_parts();
    }

    /// Sets the text shown below the header, centered in gray and wrapped, while the model has
    /// no rows, such as "No files yet" or "No matches".  The headers stay visible.  Without text
    /// (and without [`TableView::placeholder_widget`]) an empty table is blank.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into()).filter(|t| !t.is_empty());
        self
    }

    /// Sets a widget shown instead of the placeholder text while the model has no rows, for an
    /// empty state with an icon or a button.  The table sizes it to fill the area below the
    /// header.  Call it before the table is added to a window; it is not changed afterwards.
    ///
    /// # Arguments
    ///
    /// * `widget` - The widget.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn placeholder_widget(mut self, widget: impl Widget) -> Self {
        self.placeholder_widget = Some(Box::new(widget));
        self
    }

    /// Returns the text shown while the model has no rows.
    ///
    /// # Returns
    ///
    /// The text, or `None` if there is none.
    pub fn get_placeholder(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    /// Changes the text shown while the model has no rows.
    ///
    /// # Arguments
    ///
    /// * `text` - The text, or `None` for none.
    pub fn set_placeholder(&mut self, text: Option<String>) {
        self.placeholder = text.filter(|t| !t.is_empty());
        self.request_arrange_parts();
    }

    /// Returns the number of rows in the model, as of the last time the table synchronized.
    ///
    /// # Returns
    ///
    /// The row count.
    pub fn row_count(&self) -> usize {
        self.len
    }

    /// Returns how many rows fit below the header (and are bound while there are enough rows).
    ///
    /// # Returns
    ///
    /// The count: the height under the header and inside the frame over the row height, at most
    /// the pool size.
    pub fn visible_rows(&self) -> usize {
        self.fit_rows(self.get_size().h).min(self.pool.max(1))
    }

    /// Returns the first visible row.
    ///
    /// # Returns
    ///
    /// The row index at the top of the table.
    pub fn top_row(&self) -> usize {
        self.top
    }

    /// Returns the row that has the keyboard cursor.
    ///
    /// # Returns
    ///
    /// The row, or `None` before any selection or key.
    pub fn cursor_row(&self) -> Option<usize> {
        self.cursor
    }

    /// Returns the selected rows.
    ///
    /// # Returns
    ///
    /// The selected model rows, in ascending order.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    /// Returns whether a row is selected.
    ///
    /// # Arguments
    ///
    /// * `row` - The model row.
    ///
    /// # Returns
    ///
    /// `true` if it is selected.
    pub fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    /// Returns the selection mode.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_selection_mode(&self) -> SelectionMode {
        self.mode
    }

    /// Changes the selection mode; a selection larger than the new mode allows keeps its first
    /// row.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.mode = mode;

        if mode == SelectionMode::Single && self.selected.len() > 1 {
            let first = self.selected.iter().next().copied();

            self.selected = first.into_iter().collect();
            self.request_arrange_parts();
        }
    }

    /// Returns the row height.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    pub fn get_row_height(&self) -> u32 {
        self.row_height
    }

    /// Sets the row height and lays the rows out again.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    pub fn set_row_height(&mut self, pixels: u32) {
        self.row_height = pixels.max(1);
        self.request_arrange_parts();
    }

    /// Returns the header height.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    pub fn get_header_height(&self) -> u32 {
        self.header_height
    }

    /// Sets the header height and lays the parts out again.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least `1`.
    pub fn set_header_height(&mut self, pixels: u32) {
        self.header_height = pixels.max(1);
        self.request_arrange_parts();
    }

    /// Selects one row and scrolls it into view.  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `row` - The model row; ignored if it is past the end.
    pub fn select(&mut self, row: usize) {
        if row >= self.model.row_count() {
            return;
        }

        self.selected = BTreeSet::from([row]);
        self.cursor = Some(row);
        self.anchor = Some(row);
        self.reveal(row);
        self.request_arrange_parts();
    }

    /// Selects a range of rows (the first row only in single mode).  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows, clamped to the model.
    pub fn select_range(&mut self, rows: Range<usize>) {
        let end = rows.end.min(self.model.row_count());

        if rows.start >= end {
            return;
        }

        let end = if self.mode == SelectionMode::Single {
            rows.start + 1
        } else {
            end
        };

        self.selected = (rows.start..end).collect();
        self.cursor = Some(end - 1);
        self.anchor = Some(rows.start);
        self.reveal(end - 1);
        self.request_arrange_parts();
    }

    /// Clears the selection.  Nothing is emitted.
    pub fn clear_selection(&mut self) {
        self.selected.clear();
        self.request_arrange_parts();
    }

    /// Scrolls so a row is the first visible one (clamped).  Nothing is emitted.
    ///
    /// # Arguments
    ///
    /// * `row` - The model row to show at the top.
    pub fn scroll_to_row(&mut self, row: usize) {
        self.smooth.stop();
        self.top = row.min(self.max_top());
        self.request_arrange_parts();
    }

    /// Sets how the rows coast after a flick (see [`TableView::set_kinetic`]).
    ///
    /// # Arguments
    ///
    /// * `settings` - How they coast; [`KineticSettings::disabled`] turns coasting off.
    ///
    /// # Returns
    ///
    /// The table, for chaining.
    #[must_use]
    pub fn kinetic(mut self, settings: KineticSettings) -> Self {
        self.set_kinetic(settings);
        self
    }

    /// Sets how the rows coast after a flick on a trackpad or touch screen.  Coasting is on by
    /// default, and never happens while motion is reduced
    /// ([`Engine::set_reduced_motion`](pushrod::engine::Engine::set_reduced_motion)).
    ///
    /// # Arguments
    ///
    /// * `settings` - How they coast; [`KineticSettings::disabled`] turns coasting off.
    pub fn set_kinetic(&mut self, settings: KineticSettings) {
        self.smooth.set_settings(settings);
    }

    /// Returns how the rows coast after a flick.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn kinetic_settings(&self) -> KineticSettings {
        self.smooth.settings()
    }

    /// Returns the model.
    ///
    /// # Returns
    ///
    /// The model as its concrete type, or `None` if it is another type.
    pub fn model<M: TableModel>(&self) -> Option<&M> {
        let any: &dyn Any = &*self.model;

        any.downcast_ref::<M>()
    }

    /// Returns the model for modification, and schedules the table to read the changes it
    /// reports before the next frame.
    ///
    /// # Returns
    ///
    /// The model as its concrete type, or `None` if it is another type.
    pub fn model_mut<M: TableModel>(&mut self) -> Option<&mut M> {
        self.model_touched = true;
        self.request_arrange_parts();

        let any: &mut dyn Any = &mut *self.model;

        any.downcast_mut::<M>()
    }

    /// Adjusts the selection and scroll position for a change to the model.  The table does
    /// this itself for the changes a model reports; call it only for a model that cannot.
    ///
    /// # Arguments
    ///
    /// * `change` - The change.
    pub fn apply_change(&mut self, change: ModelChange) {
        let before = self.selected.clone();

        match change {
            ModelChange::Inserted(range) => {
                let n = range.len();
                let shift = |i: usize| if i >= range.start { i + n } else { i };

                self.selected = self.selected.iter().map(|&i| shift(i)).collect();
                self.cursor = self.cursor.map(shift);
                self.anchor = self.anchor.map(shift);

                if self.top >= range.start && self.top > 0 {
                    self.top += n;
                }
            }
            ModelChange::Removed(range) => {
                let n = range.len();
                let shift = |i: usize| {
                    if i >= range.end {
                        Some(i - n)
                    } else if i >= range.start {
                        None
                    } else {
                        Some(i)
                    }
                };

                self.selected = self.selected.iter().filter_map(|&i| shift(i)).collect();
                self.cursor = self.cursor.and_then(shift);
                self.anchor = self.anchor.and_then(shift);
                self.top = self
                    .top
                    .saturating_sub(n.min(self.top.saturating_sub(range.start)));
            }
            ModelChange::Reset => {
                self.selected.clear();
                self.cursor = None;
                self.anchor = None;
                self.top = 0;
            }
            _ => {}
        }

        if self.selected != before {
            self.selection_unreported = true;
        }

        self.request_arrange_parts();
    }

    /// Returns where the first column starts, relative to the table: inside the frame, or
    /// beside the scroll bar when a right-to-left table shows it at the left edge.
    ///
    /// # Returns
    ///
    /// The left edge in pixels.
    fn content_left(&self) -> i32 {
        if self.is_rtl() && self.bar_shown() {
            DEFAULT_THICKNESS as i32
        } else {
            FRAME as i32
        }
    }

    /// Returns the width the rows and headers share: the table less its frame and the scroll
    /// bar, if shown.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn content_width(&self) -> u32 {
        // The columns end at the scroll bar's left border, or at the frame without a scroll bar.
        let right = if self.bar_shown() {
            DEFAULT_THICKNESS
        } else {
            FRAME
        };

        self.get_size().w.saturating_sub(FRAME + right)
    }

    /// Works out where each column is, leaving out the columns that start past the right edge
    /// and cutting the last one short at it.
    ///
    /// # Returns
    ///
    /// One [`Slot`] per column in view, left to right.
    fn slots(&self) -> Vec<Slot> {
        let limit = self.content_width() as i32;
        let mut x = 0;
        let mut slots = Vec::with_capacity(self.columns.len());

        for column in &self.columns {
            if x >= limit {
                break;
            }

            slots.push(Slot {
                x,
                width: column.width.min((limit - x) as u32),
                align_index: align_index(column.align),
            });
            x += column.width as i32;
        }

        slots
    }

    /// Returns where the drag outline goes while a column edge is dragged in outline mode: the
    /// column at its new width, from the header to the bottom of the rows.
    ///
    /// # Arguments
    ///
    /// * `drag` - The drag in progress.
    /// * `ctx` - The event context; its origin is the table's window position.
    ///
    /// # Returns
    ///
    /// The outline in window coordinates, or `None` if the column is not on screen.
    fn column_outline(&self, drag: Drag, ctx: &EventCtx) -> Option<Rect> {
        let slot = self.slots().get(drag.column).copied()?;

        Some(Rect::new(
            ctx.origin().x + self.content_left() + slot.x,
            ctx.origin().y + FRAME as i32,
            drag.wanted,
            self.get_size().h.saturating_sub(2 * FRAME),
        ))
    }

    /// Sets a column's width, never below its minimum, and lays the parts out again.
    ///
    /// # Arguments
    ///
    /// * `index` - The column; ignored if there is none.
    /// * `width` - The wanted width.
    fn apply_width(&mut self, index: usize, width: u32) {
        if let Some(column) = self.columns.get_mut(index) {
            let width = width.max(column.min_width);

            if column.width != width {
                column.width = width;
                self.request_arrange_parts();
            }
        }
    }

    /// Returns the largest first-visible row.
    ///
    /// # Returns
    ///
    /// Row count less the visible rows; `0` when everything fits.
    fn max_top(&self) -> usize {
        self.len.saturating_sub(self.visible_rows())
    }

    /// Returns whether the scroll bar is shown.
    ///
    /// # Returns
    ///
    /// `true` if the model has more rows than fit.
    fn bar_shown(&self) -> bool {
        self.len > self.visible_rows()
    }

    /// Shows or hides the scroll bar and sets its thumb.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `id` - The bar's ID.
    fn update_scroll_bar(&self, cache: &mut WidgetCache, id: WidgetId) {
        let shown = self.bar_shown();

        if let Some(widget) = cache.get_mut(id)
            && widget.is_hidden() == shown
        {
            widget.set_hidden(!shown);
        }

        let Some(bar) = cache.get_as_mut::<ScrollBar>(id) else {
            return;
        };
        let max = self.max_top();

        bar.set_proportion(self.visible_rows() as f64, self.len.max(1) as f64);

        if max == 0 {
            bar.set_step(0.0);
            bar.set_value(0.0);
            return;
        }

        bar.set_step(1.0 / max as f64);

        if (bar.get_value() * max as f64).round() as usize != self.top {
            bar.set_value(self.top as f64 / max as f64);
        }
    }

    /// Finds the column whose header cell a part is.
    ///
    /// # Arguments
    ///
    /// * `part` - A part's ID (the widget under the pointer).
    ///
    /// # Returns
    ///
    /// The column, or `None` if the part is not a header cell showing a column.
    fn header_for_part(&self, part: WidgetId) -> Option<usize> {
        let column = self
            .parts
            .list("header")
            .iter()
            .position(|&id| id == part)?;

        (column < self.columns.len()).then_some(column)
    }

    /// Finds the model row a part shows.
    ///
    /// # Arguments
    ///
    /// * `part` - A part's ID (the widget under the pointer).
    ///
    /// # Returns
    ///
    /// The model row, or `None` if the part is not a row showing one.
    fn row_for_part(&self, part: WidgetId) -> Option<usize> {
        let slot = self.parts.list("row").iter().position(|&id| id == part)?;
        let row = self.top + slot;

        (row < self.len).then_some(row)
    }

    /// Handles a press on a header: near its right edge it starts a resize, elsewhere it sorts.
    ///
    /// # Arguments
    ///
    /// * `column` - The column pressed.
    /// * `x` - The pointer's x from the inside of the table's left frame.
    /// * `window_x` - The pointer's x in window coordinates (what a drag is measured from).
    /// * `ctx` - The context used to post the sort event.
    fn press_header(&mut self, column: usize, x: i32, window_x: i32, ctx: &mut EventCtx) {
        let Some(slot) = self.slots().get(column).copied() else {
            return;
        };

        if x >= slot.x + slot.width as i32 - GRIP_WIDTH {
            self.drag = Some(Drag {
                column,
                start_x: window_x,
                start_width: self.columns[column].width,
                outline: self.effective_drawing_mode(ctx).is_outline(),
                wanted: self.columns[column].width,
            });

            return;
        }

        if !self.columns[column].sortable {
            return;
        }

        let ascending = match self.sort {
            Some((c, asc)) if c == column => !asc,
            _ => true,
        };
        let before = self.selected.clone();

        self.sort_by(column, ascending);
        self.report(&before, ctx);
        ctx.post(
            EventTarget::ApplicationOnly,
            SortChanged {
                id: self.get_id(),
                column,
                ascending,
            },
        );
    }

    /// Scrolls so a row is within the visible rows.
    ///
    /// # Arguments
    ///
    /// * `row` - The model row.
    fn reveal(&mut self, row: usize) {
        let visible = self.visible_rows();

        if row < self.top {
            self.top = row;
        } else if row >= self.top + visible {
            self.top = row + 1 - visible;
        }

        self.top = self.top.min(self.max_top());
    }

    /// Returns whether the rows can scroll at all in a direction: the first visible row is not
    /// already at that end.
    ///
    /// # Arguments
    ///
    /// * `rows` - The direction and distance; positive shows rows further down.
    ///
    /// # Returns
    ///
    /// `true` if some of it can be applied.
    fn can_scroll(&self, rows: f32) -> bool {
        (rows > 0.0 && self.top < self.max_top()) || (rows < 0.0 && self.top > 0)
    }

    /// Scrolls by a fractional number of rows: the whole rows now, the fractions once they add
    /// up (see [`SmoothScroll::take`]).
    ///
    /// # Arguments
    ///
    /// * `rows` - How many rows to scroll; positive shows rows further down.
    /// * `ctx` - The context used to emit `ViewportChanged`.
    fn scroll_rows(&mut self, rows: f32, ctx: &mut EventCtx) {
        let whole = self.smooth.take(Vector::new(0.0, rows)).y;

        if whole != 0 {
            self.scroll_top(self.top as i64 + i64::from(whole), ctx);
        }
    }

    /// Moves the first visible row from inside event handling, emitting `ViewportChanged` at
    /// once if it moved.
    ///
    /// # Arguments
    ///
    /// * `target` - The wanted first row, clamped to the table.
    /// * `ctx` - The context used to emit the event.
    ///
    /// # Returns
    ///
    /// `true` if the table scrolled.
    fn scroll_top(&mut self, target: i64, ctx: &mut EventCtx) -> bool {
        let top = target.clamp(0, self.max_top() as i64) as usize;

        if top == self.top {
            return false;
        }

        self.top = top;
        self.reported_top = top;
        self.request_arrange_parts();
        ctx.emit(Event::ViewportChanged {
            id: self.get_id(),
            offset: point(0, top as i32),
        });

        true
    }

    /// Applies a click on a row to the selection.
    ///
    /// # Arguments
    ///
    /// * `row` - The model row clicked.
    /// * `modifiers` - The modifier keys held.
    fn click_row(&mut self, row: usize, modifiers: Modifiers) {
        let extend = modifiers.contains(Modifiers::SHIFT) && self.mode != SelectionMode::Single;
        let toggle = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI)
            && self.mode == SelectionMode::Multiple;

        if extend {
            let from = self.anchor.unwrap_or(row);

            self.selected = (from.min(row)..=from.max(row)).collect();
        } else if toggle {
            if !self.selected.remove(&row) {
                self.selected.insert(row);
            }

            self.anchor = Some(row);
        } else {
            self.selected = BTreeSet::from([row]);
            self.anchor = Some(row);
        }

        self.cursor = Some(row);
        self.reveal(row);
        self.request_arrange_parts();
    }

    /// Moves the keyboard cursor, selecting as it goes.
    ///
    /// # Arguments
    ///
    /// * `row` - The row to move to.
    /// * `extend` - Whether Shift is held (extend from the anchor).
    fn move_cursor(&mut self, row: usize, extend: bool) {
        if extend && self.mode != SelectionMode::Single {
            let from = self.anchor.unwrap_or(row);

            self.selected = (from.min(row)..=from.max(row)).collect();
        } else {
            self.selected = BTreeSet::from([row]);
            self.anchor = Some(row);
        }

        self.cursor = Some(row);
        self.reveal(row);
        self.request_arrange_parts();
    }

    /// Emits `SelectionChanged` if the selection differs from an earlier one.
    ///
    /// # Arguments
    ///
    /// * `before` - The selection before the change.
    /// * `ctx` - The context used to emit the event.
    fn report(&mut self, before: &BTreeSet<usize>, ctx: &mut EventCtx) {
        if &self.selected != before {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Handles a key while the table has the keyboard.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - The context used to emit events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a key the table used.
    fn handle_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let len = self.len;
        let extend = modifiers.contains(Modifiers::SHIFT);
        let page = self.visible_rows().saturating_sub(1).max(1);
        let last = len.saturating_sub(1);
        let current = self.cursor;
        let before = self.selected.clone();
        let target = match key {
            Key::Up => current.map_or(last, |c| c.saturating_sub(1)),
            Key::Down => current.map_or(0, |c| (c + 1).min(last)),
            Key::PageUp => current.map_or(0, |c| c.saturating_sub(page)),
            Key::PageDown => current.map_or(page.min(last), |c| (c + page).min(last)),
            Key::Home => 0,
            Key::End => last,
            Key::Return | Key::KpEnter => {
                if current.is_some() {
                    ctx.emit(Event::Activated { id: self.get_id() });
                    return Propagation::Stop;
                }

                return Propagation::Continue;
            }
            Key::Char('a')
                if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI)
                    && self.mode != SelectionMode::Single =>
            {
                self.selected = (0..len).collect();
                self.request_arrange_parts();
                self.report(&before, ctx);

                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };

        if len > 0 {
            self.move_cursor(target, extend);
            self.report(&before, ctx);
        }

        Propagation::Stop
    }
}

/// Remembers the column widths, as `widths`, and the sort, as `sort` (the column and `1` for
/// ascending or `0` for descending).
///
/// Widths are restored only when the table still has the same number of columns, and each is
/// kept at or above its column's minimum width.  The sort is restored only for a sortable column
/// that still exists; restoring it sorts the model.
impl Persist for TableView {
    /// Writes the column widths and the sort.
    ///
    /// # Arguments
    ///
    /// * `state` - The state to fill.
    fn save_state(&self, state: &mut WidgetState) {
        state.set_ints(
            "widths",
            self.columns.iter().map(|c| i64::from(c.width)).collect(),
        );

        if let Some((column, ascending)) = self.sort {
            state.set_ints("sort", vec![column as i64, i64::from(ascending)]);
        }
    }

    /// Gives the columns their remembered widths and sorts as remembered.
    ///
    /// # Arguments
    ///
    /// * `state` - The remembered state.
    fn restore_state(&mut self, state: &WidgetState) {
        if let Some(widths) = state
            .ints("widths")
            .filter(|w| w.len() == self.columns.len())
        {
            for (index, &width) in widths.iter().enumerate() {
                if let Ok(width) = u32::try_from(width) {
                    self.apply_width(index, width);
                }
            }
        }

        if let Some(&[column, ascending]) = state.ints("sort")
            && let Ok(column) = usize::try_from(column)
            && self.columns.get(column).is_some_and(|c| c.sortable)
        {
            self.sort_by(column, ascending != 0);
        }
    }
}
