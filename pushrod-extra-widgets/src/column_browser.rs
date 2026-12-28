// Column Browser Widget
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

//! # Column browser
//!
//! Columns of lists, side by side: selecting an item in one column fills the next with what is
//! in it, so the whole path to the selection stays in view.  For file trees and other deep
//! hierarchies.
//!
//! ```text
//!   ┌──────────────┬──────────────┬──────────────┐
//!   │ Applications │ user       ▶ │ Desktop      │
//!   │ Library      │ guest        │ Documents  ▶ │
//!   │ System       │ shared       │ Music        │
//!   │ Users      ▶ │              │ Projects   ▶ │   ▶: there is more inside
//!   └──────────────┴──────────────┴──────────────┘
//!     selected: Users  →  user  →  (nothing yet)
//! ```
//!
//! The items come from a [`TreeSource`], the same trait a
//! [`TreeView`](crate::tree_view::TreeView) reads, so
//! [`VecTree`](crate::tree_view::VecTree) works here too.  The browser asks for the children of
//! an item only once the item is selected.
//!
//! A [`ColumnBrowser`] is a [`Composite`]: each column is a [`ListView`], and the columns stand
//! in a [`Container`] that scrolls sideways once they no longer fit.
//!
//! | Input | What happens |
//! |---|---|
//! | Click a row | selects the item; if there is more inside it, the next column shows that |
//! | Up, Down, Page Up, Page Down, Home, End, letters | move the selection in the column, as in a [`ListView`] |
//! | Right | goes to the next column, and selects its first item if none is |
//! | Left | goes back to the column before, and clears the selection of the one left |
//! | Double-click or Return on an item with nothing inside | activates it |
//! | Drag the line at a column's right edge | resizes the column |
//!
//! After every change the browser scrolls sideways so the selection is in view, and the newest
//! column too when both fit.  With [`ColumnBrowser::preview`], a pane after the last column
//! describes the selected item when there is nothing inside it.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`PathSelected`] `{ id, path }`, with the standard `SelectionChanged { id }` | the user changes the selection | [`ColumnBrowserCallbacks::on_path_change`], or `Engine::on_selection_change` |
//! | [`PathActivated`] `{ id, path }`, with the standard `Activated { id }` | double-click or Return on an item with nothing inside | [`ColumnBrowserCallbacks::on_path_activate`], or `Engine::on_activate` |
//!
//! The path lists the selected item of each column, from the first column on, as the source
//! numbers them.  Changes made from code emit nothing.
//!
//! ```mermaid
//! flowchart LR
//!   U[click / key] --> L[ListView of a column]
//!   L -- its selection --> B[ColumnBrowser]
//!   B -- children of the selected item --> S[TreeSource]
//!   B -- fills the next column --> N[next ListView]
//!   B -- PathSelected / PathActivated --> A[application callbacks]
//! ```
//!
//! # Parts
//!
//! The parts are `container` (the [`Container`] the columns scroll in), and `left_edge` and
//! `right_edge` (the lines that close the frame while a column is cut off).  The columns' list
//! views are children of the container's content; get them with
//! [`ColumnBrowser::column_lists`].  The keyboard focus goes to a column's list view.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::column_browser::{ColumnBrowser, ColumnBrowserCallbacks};
//! use pushrod_extra_widgets::tree_view::VecTree;
//!
//! let mut engine: Engine<Vec<u64>> = Engine::new(size(480, 200), 30);
//! let folders = VecTree::outline("Library\nUsers\n\tguest\n\tshared\n\t\tnotes.txt");
//! let mut browser = ColumnBrowser::new(folders).at(12, 12).size(421, 124);
//!
//! // Users (1), then shared (3): three columns are shown.
//! assert!(browser.select_path(&[1, 3]));
//! assert_eq!(browser.selected_texts(), ["Users", "shared"]);
//! assert_eq!(browser.column_count(), 3);
//!
//! let id = engine.add_widget(browser);
//!
//! engine.on_path_activate(id, |opened, _ui, _id, path| opened.extend(path.last()));
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, Wrap};
use pushrod::pointer::PointerShape;
use pushrod::properties::{Property, core_properties, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::container::Container;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::list_view::{ListModel, ListRow, ListView, ModelChange, RowStyle};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::scroll_bar::DEFAULT_THICKNESS;
use pushrod_widgets::text::Text;

use crate::tree_view::TreeSource;

/// The width a column has until [`ColumnBrowser::column_width`] or the user changes it, in
/// pixels.
pub const DEFAULT_COLUMN_WIDTH: u32 = 140;

/// The narrowest a column can be made, in pixels.
pub const MIN_COLUMN_WIDTH: u32 = 40;

/// The size of a new browser: three columns, and six rows.
const DEFAULT_SIZE: Size = Size {
    w: 3 * DEFAULT_COLUMN_WIDTH + 1,
    h: 124,
};

/// How far from the line at a column's right edge a press still starts resizing it, in pixels.
const GRIP_REACH: i32 = 2;

/// The space between the preview pane's frame and its text, in pixels.
const PREVIEW_PADDING: u32 = 6;

/// The name of the part the columns scroll in.
const CONTAINER_PART: &str = "container";

/// The names of the lines drawn over the left and right ends of the columns.
const EDGE_PARTS: [&str; 2] = ["left_edge", "right_edge"];

/// The properties a form can set, besides the core's.
pub(crate) const PROPERTY_NAMES: [&str; 1] = ["column_width"];

/// The payload fields of both events.
const PATH_FIELDS: &[PayloadField] = &[
    PayloadField::new("id", "WidgetId"),
    PayloadField::new("path", "Vec<u64>"),
];

/// The events a column browser emits, for the widget registry.
pub(crate) const COLUMN_BROWSER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "The selected path changed.",
        EventKind::SelectionChanged,
        &[],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "PathSelected",
        "The user changed the selected path.",
        EventKind::Custom,
        PATH_FIELDS,
    )
    .with_callback("on_path_change"),
    EventInfo::new(
        "Activated",
        "An item with nothing inside was double-clicked, or Return was pressed on it.",
        EventKind::Activated,
        &[],
    )
    .with_callback("on_activate"),
    EventInfo::new(
        "PathActivated",
        "An item with nothing inside was double-clicked, or Return was pressed on it.",
        EventKind::Custom,
        PATH_FIELDS,
    )
    .with_callback("on_path_activate"),
];

/// Payload of the custom event posted when the user changes the selection.  Receive it with
/// [`ColumnBrowserCallbacks::on_path_change`], or with `Engine::on_custom::<PathSelected, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PathSelected {
    /// The column browser.
    pub id: WidgetId,
    /// The selected item of each column, from the first column on, as the [`TreeSource`] numbers
    /// them; empty when nothing is selected.
    pub path: Vec<u64>,
}

/// Payload of the custom event posted when the user double-clicks an item with nothing inside
/// it, or presses Return on it.  Receive it with [`ColumnBrowserCallbacks::on_path_activate`],
/// or with `Engine::on_custom::<PathActivated, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PathActivated {
    /// The column browser.
    pub id: WidgetId,
    /// The way to the item, from the first column on, as the [`TreeSource`] numbers the items;
    /// the item activated is the last.
    pub path: Vec<u64>,
}

/// Registers column browser callbacks on an [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait ColumnBrowserCallbacks<S> {
    /// Registers a callback that runs each time the user changes the selection.
    /// `Engine::on_selection_change` runs then too, but is not told the path.
    ///
    /// # Arguments
    ///
    /// * `id` - The column browser.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the browser's ID, and
    ///   the selected item of each column, from the first column on.
    fn on_path_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &[u64]) + 'static;

    /// Registers a callback that runs each time the user double-clicks an item with nothing
    /// inside it, or presses Return on it.  `Engine::on_activate` runs then too, but is not told
    /// the path.
    ///
    /// # Arguments
    ///
    /// * `id` - The column browser.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the browser's ID, and
    ///   the way to the item; the item is the last.
    fn on_path_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &[u64]) + 'static;
}

impl<S: 'static> ColumnBrowserCallbacks<S> for Engine<S> {
    /// See [`ColumnBrowserCallbacks::on_path_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The column browser.
    /// * `callback` - The callback.
    fn on_path_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &[u64]) + 'static,
    {
        self.on_custom::<PathSelected, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, &event.path);
            }
        });
    }

    /// See [`ColumnBrowserCallbacks::on_path_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The column browser.
    /// * `callback` - The callback.
    fn on_path_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &[u64]) + 'static,
    {
        self.on_custom::<PathActivated, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, &event.path);
            }
        });
    }
}

/// The application's source, shared by the browser and the model of each column.
type SharedSource = Rc<RefCell<Box<dyn TreeSource>>>;

/// The items one column shows, shared by the browser and the column's model.
type Level = Rc<RefCell<Vec<u64>>>;

/// Describes an item with nothing inside it, for the preview pane.
type Describe = Box<dyn Fn(&dyn TreeSource, u64) -> String>;

/// The model of one column's list view: the items of a [`Level`], with the source's text.
struct LevelModel {
    source: SharedSource,
    level: Level,
}

impl ListModel for LevelModel {
    /// Returns the number of items in the column.
    ///
    /// # Returns
    ///
    /// The row count.
    fn len(&self) -> usize {
        self.level.borrow().len()
    }

    /// Returns the text of a row.
    ///
    /// # Arguments
    ///
    /// * `index` - The row.
    ///
    /// # Returns
    ///
    /// The item's text; empty past the end.
    fn item(&self, index: usize) -> String {
        let item = self.level.borrow().get(index).copied();

        item.map(|item| self.source.borrow().text(item, 0))
            .unwrap_or_default()
    }

    /// Reports nothing: the browser tells the list view itself when it refills a column.
    ///
    /// # Returns
    ///
    /// No changes.
    fn take_changes(&mut self) -> Vec<ModelChange> {
        Vec::new()
    }
}

/// One column: its list view, and the items it shows.
struct Column {
    list: WidgetId,
    level: Level,
}

/// Something the user did that waits for the parts to be brought up to date.
#[derive(Debug, Clone, Copy)]
enum Action {
    /// Left was pressed in a column.
    Left(usize),
    /// Right was pressed in a column.
    Right(usize),
    /// Return was pressed in a column.
    Return(usize),
    /// A widget inside the browser was double-clicked.
    DoubleClick(WidgetId),
}

/// A column being resized by its right edge.
#[derive(Debug, Clone, Copy)]
struct Resize {
    column: usize,
    /// Where the pointer was pressed, in the window.
    from: i32,
    /// The column's width then.
    width: u32,
}

/// Columns of lists where selecting an item in one column fills the next.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::column_browser::ColumnBrowser;
/// use pushrod_extra_widgets::tree_view::VecTree;
///
/// let folders = VecTree::outline("Documents\n\tLetters\n\tReports\n\t\tq3.txt\nPictures");
/// let mut browser = ColumnBrowser::new(folders).column_width(160);
///
/// assert_eq!(browser.column_count(), 1);
/// assert!(browser.select_path(&[0, 2, 3]));
/// assert_eq!(browser.selected_item(), Some(3));
/// // q3.txt has nothing inside it, so no fourth column opens.
/// assert_eq!(browser.column_count(), 3);
/// ```
pub struct ColumnBrowser {
    core: WidgetCore,
    parts: PartList,
    source: SharedSource,
    /// The width of a column the user has not resized.
    column_width: u32,
    /// The width of each column the user resized, by its place; `None` for the others.
    widths: Vec<Option<u32>>,
    /// The selected item of each column, from the first on.
    path: Vec<u64>,
    /// The list views made so far, by column.  Those past `shown` are hidden, and used again.
    columns: Vec<Column>,
    /// How many columns are in use.
    shown: usize,
    /// The first column whose list view has to be filled again from `path`.
    stale_from: Option<usize>,
    /// Describes the selected item in the preview pane; `None` for no pane.
    describe: Option<Describe>,
    /// The preview pane's frame and text, once made.
    preview: Option<(WidgetId, WidgetId)>,
    /// What the user did since the parts were last brought up to date.
    actions: Vec<Action>,
    resize: Option<Resize>,
    /// The column whose list view takes the keyboard when the parts are brought up to date.
    focus: Option<usize>,
    /// Scroll the selection into view when the parts are brought up to date.
    reveal: bool,
    /// How far the columns are scrolled sideways, in pixels.
    scrolled: i32,
    /// Whether the scroll bar under the columns is shown.
    bar_shown: bool,
    /// The content size last given to the container.
    content: Size,
    /// The height the list views were made for.
    pool_height: u32,
}

impl fmt::Debug for ColumnBrowser {
    /// Formats the browser's state; the source is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ColumnBrowser")
            .field("core", &self.core)
            .field("column_width", &self.column_width)
            .field("path", &self.path)
            .field("preview", &self.describe.is_some())
            .finish_non_exhaustive()
    }
}

impl ColumnBrowser {
    /// Creates a browser of the items in a source, with nothing selected: one column, showing
    /// the items at the top level.
    ///
    /// It is 421 by 124 pixels at the upper left-hand corner of its parent: three columns of
    /// [`DEFAULT_COLUMN_WIDTH`], six rows high.
    ///
    /// # Arguments
    ///
    /// * `source` - The items, such as a [`VecTree`](crate::tree_view::VecTree).  Column 0 of
    ///   [`TreeSource::text`] is shown.
    ///
    /// # Returns
    ///
    /// The new browser.
    pub fn new(source: impl TreeSource) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION,
        );

        Self {
            core,
            parts: PartList::new(),
            source: Rc::new(RefCell::new(Box::new(source))),
            column_width: DEFAULT_COLUMN_WIDTH,
            widths: Vec::new(),
            path: Vec::new(),
            columns: Vec::new(),
            shown: 0,
            stale_from: Some(0),
            describe: None,
            preview: None,
            actions: Vec::new(),
            resize: None,
            focus: None,
            reveal: false,
            scrolled: 0,
            bar_shown: false,
            content: Size::default(),
            pool_height: 0,
        }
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
    /// The browser, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, the scroll bar under the columns included.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The browser, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Sets the width of the columns.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The width, at least [`MIN_COLUMN_WIDTH`]; [`DEFAULT_COLUMN_WIDTH`] by
    ///   default.
    ///
    /// # Returns
    ///
    /// The browser, for chaining.
    #[must_use]
    pub fn column_width(mut self, pixels: u32) -> Self {
        self.set_column_width(pixels);
        self
    }

    /// Adds a preview pane: when the selected item has nothing inside it, a pane after the last
    /// column shows what `describe` says about it, wrapped to the pane's width.
    ///
    /// # Arguments
    ///
    /// * `describe` - Called with the source and the selected item; returns the text to show,
    ///   such as a file's kind, size, and date.
    ///
    /// # Returns
    ///
    /// The browser, for chaining.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::column_browser::ColumnBrowser;
    /// use pushrod_extra_widgets::tree_view::VecTree;
    ///
    /// // The second cell of each line is the file's size.
    /// let files = VecTree::outline("Reports\n\tq3.txt\t12 KB");
    /// let browser = ColumnBrowser::new(files)
    ///     .preview(|source, item| format!("{}\n{}", source.text(item, 0), source.text(item, 1)));
    ///
    /// assert!(browser.has_preview());
    /// ```
    #[must_use]
    pub fn preview(mut self, describe: impl Fn(&dyn TreeSource, u64) -> String + 'static) -> Self {
        self.describe = Some(Box::new(describe));
        self.changed();
        self
    }

    /// Returns whether the browser has a preview pane ([`ColumnBrowser::preview`]).
    ///
    /// # Returns
    ///
    /// `true` if it describes selected items with nothing inside them.
    pub fn has_preview(&self) -> bool {
        self.describe.is_some()
    }

    /// Returns the width of a column the user has not resized.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    pub fn get_column_width(&self) -> u32 {
        self.column_width
    }

    /// Sets the width of the columns, and of the preview pane.  Columns the user resized take
    /// this width too.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The width; less than [`MIN_COLUMN_WIDTH`] is raised to it.
    pub fn set_column_width(&mut self, pixels: u32) {
        self.column_width = pixels.max(MIN_COLUMN_WIDTH);
        self.widths.clear();
        self.changed();
    }

    /// Returns the width of one column, which differs from the others once the user has dragged
    /// its edge.
    ///
    /// # Arguments
    ///
    /// * `column` - The column, counted from 0 at the left.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    pub fn width_of_column(&self, column: usize) -> u32 {
        self.widths
            .get(column)
            .copied()
            .flatten()
            .unwrap_or(self.column_width)
    }

    /// Sets the width of one column, as the user does by dragging its right edge.
    ///
    /// # Arguments
    ///
    /// * `column` - The column, counted from 0 at the left.
    /// * `pixels` - The width; less than [`MIN_COLUMN_WIDTH`] is raised to it.
    pub fn resize_column(&mut self, column: usize, pixels: u32) {
        if self.widths.len() <= column {
            self.widths.resize(column + 1, None);
        }

        self.widths[column] = Some(pixels.max(MIN_COLUMN_WIDTH));
        self.changed();
    }

    /// Returns the selection: the selected item of each column, from the first column on.
    ///
    /// # Returns
    ///
    /// The items, as the source numbers them; empty when nothing is selected.
    pub fn selected_path(&self) -> &[u64] {
        &self.path
    }

    /// Returns the item selected in the last column that has a selection.
    ///
    /// # Returns
    ///
    /// The item, or `None` when nothing is selected.
    pub fn selected_item(&self) -> Option<u64> {
        self.path.last().copied()
    }

    /// Returns the text of each item of the selection, for a path line or a window title.
    ///
    /// # Returns
    ///
    /// The texts, from the first column on.
    pub fn selected_texts(&self) -> Vec<String> {
        let source = self.source.borrow();

        self.path.iter().map(|&item| source.text(item, 0)).collect()
    }

    /// Selects a path, opening a column for each item on it, and scrolls it into view.  No event
    /// is emitted.
    ///
    /// # Arguments
    ///
    /// * `path` - An item of the top level, then one of its children, and so on; empty to select
    ///   nothing.
    ///
    /// # Returns
    ///
    /// `false`, changing nothing, if an item is not among the children of the one before it.
    pub fn select_path(&mut self, path: &[u64]) -> bool {
        let mut parent = None;

        for &item in path {
            if !self.source.borrow().children(parent).contains(&item) {
                return false;
            }

            parent = Some(item);
        }

        self.path = path.to_vec();
        self.reveal = true;
        self.refresh();
        true
    }

    /// Returns how many columns are shown: one for the top level, and one for each selected item
    /// that has something inside it.  The preview pane is not counted.
    ///
    /// # Returns
    ///
    /// The number of columns, at least 1.
    pub fn column_count(&self) -> usize {
        let opens = |&item: &u64| self.source.borrow().has_children(item);

        self.path.len() + usize::from(self.path.last().is_none_or(opens))
    }

    /// Returns the list view of each column shown, from the left.  They are created when the
    /// browser is added to a window, and when a column opens for the first time.
    ///
    /// # Returns
    ///
    /// The IDs of the [`ListView`]s; give one the keyboard focus to focus that column.
    pub fn column_lists(&self) -> Vec<WidgetId> {
        self.columns[..self.shown]
            .iter()
            .map(|column| column.list)
            .collect()
    }

    /// Changes the source's items, then reads them again.  A selected item that is gone ends the
    /// selection there.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes the source.
    ///
    /// # Returns
    ///
    /// `false`, without calling `change`, if the source is not a `T`.
    pub fn update_source<T: TreeSource>(&mut self, change: impl FnOnce(&mut T)) -> bool {
        {
            let mut source = self.source.borrow_mut();
            let any: &mut dyn Any = &mut **source;
            let Some(source) = any.downcast_mut::<T>() else {
                return false;
            };

            change(source);
        }

        self.refresh();
        true
    }

    /// Reads the items again, after the source changed by another way than
    /// [`ColumnBrowser::update_source`].  A selected item that is gone ends the selection there.
    pub fn refresh(&mut self) {
        self.stale_from = Some(0);
        self.changed();
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the column a list view shows.
    fn column_of(&self, list: WidgetId) -> Option<usize> {
        self.columns[..self.shown]
            .iter()
            .position(|column| column.list == list)
    }

    /// Returns where a column starts, in the scrolled content.  The frames of neighbouring
    /// columns share a line, so a column is one pixel wider than its width.
    fn column_x(&self, column: usize) -> i32 {
        (0..column).map(|i| self.width_of_column(i)).sum::<u32>() as i32
    }

    /// Returns the height of the columns: the browser's, less the scroll bar when it is shown.
    fn view_height(&self) -> u32 {
        let height = self.get_size().h;

        if self.bar_shown {
            height.saturating_sub(DEFAULT_THICKNESS)
        } else {
            height
        }
    }

    /// Returns the column whose right edge is at a position in the browser, for resizing.
    fn edge_at(&self, at: Point) -> Option<usize> {
        if at.y < 0 || at.y >= self.view_height() as i32 {
            return None;
        }

        let x = at.x + self.scrolled;

        (0..self.shown).find(|&column| (x - self.column_x(column + 1)).abs() <= GRIP_REACH)
    }

    /// Returns whether the preview pane is shown: there is one, and the selection ends on an
    /// item with nothing inside it.
    fn preview_shown(&self) -> bool {
        self.describe.is_some()
            && self
                .path
                .last()
                .is_some_and(|&item| !self.source.borrow().has_children(item))
    }

    /// Makes the list view of a new column, in the container's content.
    fn add_column(&mut self, cache: &mut WidgetCache, content: WidgetId) {
        let level = Level::default();
        let (source, items) = (Rc::clone(&self.source), Rc::clone(&level));
        let model = LevelModel {
            source: Rc::clone(&self.source),
            level: Rc::clone(&level),
        };
        // The list is made as tall as the browser, so it has a row widget for every row that
        // can show; `place` then gives it the height the columns have.
        let list = ListView::new(model)
            .size(self.column_width + 1, self.pool_height)
            .row_style(move |row| {
                let item = items.borrow().get(row).copied();

                if item.is_some_and(|item| source.borrow().has_children(item)) {
                    RowStyle::default().with_arrow()
                } else {
                    RowStyle::default()
                }
            });
        let list = cache.add_child(content, Box::new(list));

        self.columns.push(Column { list, level });
    }

    /// Removes every list view when the browser has grown taller than they were made for, so
    /// they are made again with enough rows.
    fn renew_columns(&mut self, cache: &mut WidgetCache) {
        let height = self.get_size().h;

        if height <= self.pool_height {
            return;
        }

        for column in self.columns.drain(..) {
            // The list is a child of the content; one already gone needs no removing.
            let _ = cache.remove(column.list);
        }

        self.pool_height = height;
        self.shown = 0;
        self.stale_from = Some(0);
    }

    /// Follows the list views: the first column whose selection differs from the path was
    /// changed by the user, which ends the path there.
    fn follow_lists(&mut self, cache: &WidgetCache) {
        for (k, column) in self.columns[..self.shown].iter().enumerate() {
            let Some(view) = cache.get_as::<ListView>(column.list) else {
                continue;
            };
            let row = view.selected_rows().first().copied();
            let item = row.and_then(|row| column.level.borrow().get(row).copied());

            if item != self.path.get(k).copied() {
                self.path.truncate(k);
                self.path.extend(item);
                self.stale_from = Some(k + 1);
                self.reveal = true;
                break;
            }
        }
    }

    /// Fills the list views again from the path, from one column on, and hides those no longer
    /// needed.  A selected item its column no longer has ends the path there.
    fn fill_columns(&mut self, cache: &mut WidgetCache, content: WidgetId, from: usize) {
        let mut k = from;

        loop {
            let parent = match k.checked_sub(1).map(|before| self.path.get(before)) {
                None => None,
                Some(Some(&item)) if self.source.borrow().has_children(item) => Some(item),
                Some(_) => break,
            };
            let items = self.source.borrow().children(parent);
            let row = self
                .path
                .get(k)
                .map(|item| items.iter().position(|other| other == item));

            if row == Some(None) {
                self.path.truncate(k);
            }

            if k == self.columns.len() {
                self.add_column(cache, content);
            }

            let column = &self.columns[k];

            *column.level.borrow_mut() = items;

            if let Some(view) = cache.get_as_mut::<ListView>(column.list) {
                view.apply_change(ModelChange::Reset);

                if let Some(row) = row.flatten() {
                    view.select(row);
                }

                if view.is_hidden() {
                    view.set_hidden(false);
                }
            }

            k += 1;
        }

        for column in &self.columns[k..] {
            if let Some(view) = cache.get_as_mut::<ListView>(column.list)
                && !view.is_hidden()
            {
                view.set_hidden(true);
            }
        }

        self.shown = k;
    }

    /// Does what the user asked with a key or a double-click.
    ///
    /// # Arguments
    ///
    /// * `action` - What the user did.
    /// * `cache` - The cache holding the list views.
    ///
    /// # Returns
    ///
    /// `true` if the selected item was activated.
    fn apply(&mut self, action: Action, cache: &WidgetCache) -> bool {
        let is_leaf = |item: u64| !self.source.borrow().has_children(item);

        match action {
            Action::Left(column) => {
                if let Some(before) = column.checked_sub(1) {
                    if self.path.len() > column {
                        self.path.truncate(column);
                        self.stale_from = Some(column);
                    }

                    self.focus = Some(before);
                    self.reveal = true;
                }

                false
            }
            Action::Right(column) => {
                let Some(&item) = self.path.get(column) else {
                    return false;
                };

                if is_leaf(item) {
                    return false;
                }

                if self.path.len() == column + 1
                    && let Some(&first) = self.source.borrow().children(Some(item)).first()
                {
                    self.path.push(first);
                    self.stale_from = Some(column + 1);
                }

                self.focus = Some(column + 1);
                self.reveal = true;
                false
            }
            Action::Return(column) => {
                self.path.len() == column + 1 && self.path.last().copied().is_some_and(is_leaf)
            }
            Action::DoubleClick(target) => {
                // Only a double-click on the row of the selected item counts: not one on a
                // column's scroll bar, or below its rows.
                let Some(row) = cache.get_as::<ListRow>(target) else {
                    return false;
                };
                let Some(column) = self.column_of(row.get_parent()) else {
                    return false;
                };
                let item = row
                    .index()
                    .and_then(|index| self.columns[column].level.borrow().get(index).copied());

                self.path.len() == column + 1
                    && item == self.path.last().copied()
                    && item.is_some_and(is_leaf)
            }
        }
    }

    /// Makes the preview pane's frame and text, in the container's content.
    fn add_preview(&mut self, cache: &mut WidgetCache, content: WidgetId) -> (WidgetId, WidgetId) {
        let mut frame = Frame::new();

        frame.set_color(Color::WHITE);

        let mut text = Text::new("");

        text.set_wrap(Wrap::Word);

        let pane = (
            cache.add_child(content, Box::new(frame)),
            cache.add_child(content, Box::new(text)),
        );

        self.preview = Some(pane);
        pane
    }

    /// Places the columns side by side and the preview pane after them, sizes the content they
    /// scroll in, and scrolls the selection into view when it changed.
    fn place(&mut self, cache: &mut WidgetCache, container: WidgetId, content: WidgetId) {
        let bounds = self.get_size();
        let end = self.column_x(self.shown);
        let preview = self.preview_shown();
        let total = end as u32 + 1 + if preview { self.column_width } else { 0 };
        let bar_shown = total > bounds.w;

        if bar_shown != self.bar_shown {
            self.bar_shown = bar_shown;
            self.set_invalidated(true);
        }

        let height = self.view_height();

        for (k, column) in self.columns[..self.shown].iter().enumerate() {
            let rect = Rect::new(self.column_x(k), 0, self.width_of_column(k) + 1, height);

            if let Some(view) = cache.get_as_mut::<ListView>(column.list) {
                set_rect(view, rect);
            }
        }

        let pane = Rect::new(end, 0, self.column_width + 1, height);

        self.place_preview(cache, content, preview.then_some(pane));

        let content_size = size(total.max(bounds.w), height);
        let mut moved = std::mem::take(&mut self.reveal);

        moved |= std::mem::replace(&mut self.content, content_size) != content_size;

        if !moved {
            return;
        }

        if let Some(view) = cache.get_as_mut::<Container>(container) {
            view.set_content_size(content_size);

            // The newest column first, then the selection: when both do not fit, the selection
            // is the one in view.
            let newest = if preview {
                pane
            } else {
                self.column_rect(self.shown.saturating_sub(1), height)
            };

            view.ensure_visible(newest);

            if let Some(selected) = self.path.len().checked_sub(1) {
                view.ensure_visible(self.column_rect(selected, height));
            }
        }

        // The container is a part of the browser, so it exists and is a composite.
        let _ = cache.arrange_parts(container);

        if let Some(view) = cache.get_as::<Container>(container) {
            self.scrolled = view.scroll_offset().x;
        }
    }

    /// Returns the rectangle of a column, in the scrolled content.
    fn column_rect(&self, column: usize, height: u32) -> Rect {
        Rect::new(
            self.column_x(column),
            0,
            self.width_of_column(column) + 1,
            height,
        )
    }

    /// Shows the preview pane in a rectangle of the content with the selected item's
    /// description, or hides it.
    fn place_preview(&mut self, cache: &mut WidgetCache, content: WidgetId, pane: Option<Rect>) {
        let Some(rect) = pane else {
            if let Some((frame, text)) = self.preview {
                for id in [frame, text] {
                    if let Some(widget) = cache.get_mut(id)
                        && !widget.is_hidden()
                    {
                        widget.set_hidden(true);
                    }
                }
            }

            return;
        };
        let (frame, text) = match self.preview {
            Some(pane) => pane,
            None => self.add_preview(cache, content),
        };
        let description = match (&self.describe, self.path.last()) {
            (Some(describe), Some(&item)) => describe(&**self.source.borrow(), item),
            _ => String::new(),
        };

        if let Some(frame) = cache.get_as_mut::<Frame>(frame) {
            set_rect(frame, rect);

            if frame.is_hidden() {
                frame.set_hidden(false);
            }
        }

        if let Some(text) = cache.get_as_mut::<Text>(text) {
            set_rect(
                text,
                Rect::new(
                    rect.x + PREVIEW_PADDING as i32,
                    rect.y + PREVIEW_PADDING as i32,
                    rect.w.saturating_sub(2 * PREVIEW_PADDING),
                    rect.h.saturating_sub(2 * PREVIEW_PADDING),
                ),
            );

            if text.get_text() != description {
                text.set_text(description);
            }

            if text.is_hidden() {
                text.set_hidden(false);
            }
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

impl Widget for ColumnBrowser {
    /// Returns the browser's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the browser's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lets the browser take Left and Right, and a press on a column's edge, before the list
    /// view they are meant for.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Brings the columns up to date when a list view below changed, which is how the browser
    /// learns that the user selected a row.
    fn descendant_changed(&mut self) {
        self.request_arrange_parts();
    }

    /// Returns the resize shape over the line at a column's right edge, and while one is
    /// dragged.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the browser.
    ///
    /// # Returns
    ///
    /// The shape, or `None` for the parent's.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        (self.resize.is_some() || self.edge_at(at).is_some()).then_some(PointerShape::ColumnResize)
    }

    /// Lists the widget's properties: the core properties, then `column_width`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int(
            "column_width",
            i64::from(self.get_column_width()),
        ));
        list
    }

    /// Sets a property by name; `column_width`, or else a core property.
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
    /// [`Error::Property`] for an unknown or read-only property, or a value it cannot have.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        let widths = i64::from(MIN_COLUMN_WIDTH)..=i64::from(u16::MAX);

        match (name, value) {
            ("column_width", PropertyValue::Int(n)) if widths.contains(n) => {
                track(self, |browser| browser.set_column_width(*n as u32))
            }
            ("column_width", PropertyValue::Int(_)) => Err(Error::property(
                "column_width",
                format!("must be at least {MIN_COLUMN_WIDTH}"),
            )),
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the white area the columns stand in, and its one-pixel frame.  The list views draw
    /// the columns, and the lines between them.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the browser.
    fn paint(&self, p: &mut dyn Painter) {
        let area = Rect::new(0, 0, self.get_size().w, self.view_height());

        p.fill_rect(area, self.style().background.unwrap_or(Color::WHITE));
        paint::border_rect(p, area, Color::BLACK, 1);
    }

    /// Describes the browser for assistive technology: a group whose value is the selected path.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.selected_texts().join(" / "))
    }

    /// Takes Left and Right from the column's list view, notes Return and a double-click for
    /// activation, and resizes a column dragged by its right edge.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, on its way to a widget inside the browser.
    /// * `ctx` - Tells the phase, and where the browser is in the window.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the browser handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if ctx.phase() != EventPhase::Capture {
            return Propagation::Continue;
        }

        match event {
            Event::KeyPressed {
                id, key, modifiers, ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                let Some(column) = self.column_of(*id) else {
                    return Propagation::Continue;
                };
                // The list view still hears Return, and emits its own `Activated`.
                let (action, used) = match key {
                    Key::Left => (Action::Left(column), Propagation::Stop),
                    Key::Right => (Action::Right(column), Propagation::Stop),
                    Key::Return | Key::KpEnter => (Action::Return(column), Propagation::Continue),
                    _ => return Propagation::Continue,
                };

                self.actions.push(action);
                self.request_arrange_parts();
                used
            }
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } => {
                let origin = ctx.origin();
                let at = point(position.x - origin.x, position.y - origin.y);

                if let Some(column) = self.edge_at(at) {
                    self.resize = Some(Resize {
                        column,
                        from: position.x,
                        width: self.width_of_column(column),
                    });

                    return Propagation::Stop;
                }

                if *count >= 2 {
                    self.actions.push(Action::DoubleClick(*id));
                    self.request_arrange_parts();
                }

                Propagation::Continue
            }
            Event::PointerMoved { position, .. } => {
                let Some(resize) = self.resize else {
                    return Propagation::Continue;
                };
                let width = i64::from(resize.width) + i64::from(position.x - resize.from);

                self.resize_column(resize.column, width.clamp(0, i64::from(u16::MAX)) as u32);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.resize.take().is_some() => Propagation::Stop,
            _ => Propagation::Continue,
        }
    }

    /// Returns the browser as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the browser as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ColumnBrowser {
    /// Creates the container the columns scroll in, then the two lines drawn over its ends.  The
    /// list views are made when the parts are first brought up to date.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let bounds = self.get_size();
        let mut container = Container::new(point(0, 0), bounds, bounds);

        // The keyboard goes to the columns.
        container.set_behavior(Behavior::empty());
        parts.add(CONTAINER_PART, container);

        for name in EDGE_PARTS {
            let mut edge = Panel::new();

            edge.set_color(Color::BLACK);
            parts.add(name, edge);
        }
    }

    /// Returns the browser's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the browser's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Follows the selection of the list views, does what the user asked with a key or a
    /// double-click, fills the columns after a change, places them, and emits the browser's
    /// events.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the list views.
    /// * `ctx` - Queues the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(container) = self.parts.get(CONTAINER_PART) else {
            return;
        };
        let Some(content) = cache.get_as::<Container>(container).map(Container::content) else {
            return;
        };
        let mut activated = false;

        self.renew_columns(cache);

        // What code changed comes first, so the list views show the path before they are read.
        if let Some(from) = self.stale_from.take() {
            self.fill_columns(cache, content, from);
        }

        // The path as code left it is the starting point: only the user's changes are reported.
        let before = self.path.clone();

        self.follow_lists(cache);

        if let Some(from) = self.stale_from.take() {
            self.fill_columns(cache, content, from);
        }

        for action in std::mem::take(&mut self.actions) {
            activated |= self.apply(action, cache);

            if let Some(from) = self.stale_from.take() {
                self.fill_columns(cache, content, from);
            }
        }

        self.place(cache, container, content);

        if let Some(column) = self.focus.take()
            && let Some(column) = self.columns[..self.shown].get(column)
        {
            cache.set_focus(column.list);
        }

        let id = self.get_id();

        if self.path != before {
            ctx.emit(Event::SelectionChanged { id });
            ctx.post(
                EventTarget::ApplicationOnly,
                PathSelected {
                    id,
                    path: self.path.clone(),
                },
            );
        }

        if activated {
            ctx.emit(Event::Activated { id });
            ctx.post(
                EventTarget::ApplicationOnly,
                PathActivated {
                    id,
                    path: self.path.clone(),
                },
            );
        }
    }

    /// Places the container over the whole browser, and a line over each end of the columns.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let height = self.view_height();
        let right = bounds.w.saturating_sub(1) as i32;
        let placements = [
            (CONTAINER_PART, Rect::new(0, 0, bounds.w, bounds.h)),
            (EDGE_PARTS[0], Rect::new(0, 0, 1, height)),
            (EDGE_PARTS[1], Rect::new(right, 0, 1, height)),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Follows the container as it scrolls, so a press finds the right column's edge.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if let Event::ViewportChanged { offset, .. } = event
            && self.parts.get(CONTAINER_PART) == Some(part)
        {
            self.scrolled = offset.x;
        }
    }
}
