// TreeView Widget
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

//! # Tree view
//!
//! A list of items inside items: file trees, outlines, and settings categories.  An item with
//! children has a triangle that opens and closes it.
//!
//! ```text
//!   ┌───────────────────────────┬─┐
//!   │ ▼ Documents               │▲│   open: its children follow, indented
//!   │   ▶ Letters               │█│   closed
//!   │   ▼ Reports               │ │
//!   │       q3.txt              │ │   no triangle: nothing in it
//!   │ ▶ Pictures                │▼│
//!   └───────────────────────────┴─┘
//! ```
//!
//! The items come from a [`TreeSource`], which the view asks for the children of an item only
//! once the item is expanded, and for the text of a row only while it is in view.  [`VecTree`] is
//! a ready-made source that keeps its items in memory.  `TreeView` draws the rows itself and is a
//! [`Composite`] with one part, the `"scroll"` bar, shown when there are more rows than fit.
//!
//! | Input | What happens |
//! |---|---|
//! | Click a triangle | expands or collapses the item, without selecting it |
//! | Click a row | selects it; Shift and Ctrl (Command on macOS) work as in a [`ListView`](pushrod_widgets::list_view::ListView), by [`SelectionMode`] |
//! | Double-click a row, or Return | activates the item |
//! | Right | expands the item, or goes to its first child |
//! | Left | collapses the item, or goes to its parent |
//! | `*` | expands every item |
//! | Up, Down, Page Up, Page Down, Home, End | move the selection; Shift extends it |
//! | Letters | jump to the next row that starts with them |
//! | Drag a row ([`TreeView::draggable`]) | moves the item to where the line shows; dragging right puts it deeper, dragging left less deep; Escape cancels |
//!
//! Collapsing an item that holds the selection selects the item instead, so what is selected is
//! always in a row.  With [`TreeView::column`], a header shows above the rows: click it to sort,
//! drag its edges to resize a column.
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | `SelectionChanged { id }` | the user changes the selection | `Engine::on_selection_change` |
//! | [`ItemExpanded`] | the user expands an item | [`TreeViewCallbacks::on_expand`] |
//! | [`ItemCollapsed`] | the user collapses an item | [`TreeViewCallbacks::on_collapse`] |
//! | [`ItemActivated`], with the standard `Activated { id }` | double-click or Return | [`TreeViewCallbacks::on_item_activate`], or `Engine::on_activate` |
//! | [`ItemMoved`] | the user drops an item in another place | [`TreeViewCallbacks::on_item_move`] |
//! | [`TreeSorted`] | the user clicks the header of a sortable column | `Engine::on_custom` |
//! | [`TreeColumnResized`] | the user finishes resizing a column | `Engine::on_custom` |
//! | `ViewportChanged { id, offset }` | the rows scroll; `offset.y` is the first row in view | `Engine::on_event` |
//!
//! Changes made from code emit nothing.
//!
//! ```mermaid
//! flowchart LR
//!   U[click / key / drag] --> V[TreeView]
//!   V -- children of an item, when expanded --> S[TreeSource]
//!   V -- text of the rows in view --> S
//!   V -- move_item, when dropped --> S
//!   V -- SelectionChanged / ItemExpanded / ItemCollapsed / ItemActivated / ItemMoved --> A[application callbacks]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::tree_view::{TreeView, TreeViewCallbacks, VecTree};
//!
//! let mut engine: Engine<Vec<u64>> = Engine::new(size(300, 200), 30);
//! let source = VecTree::outline("Documents\n\tLetters\n\tReports\n\t\tq3.txt\nPictures");
//! let tree = engine.add_widget(TreeView::new(source).at(12, 12).size(196, 122));
//!
//! engine.on_item_activate(tree, |opened, _ui, _id, item| opened.push(item));
//!
//! let view = engine.widgets().get_as_mut::<TreeView>(tree).unwrap();
//!
//! assert_eq!(view.shown_items(), [0, 4]);
//! view.expand(0);
//! assert_eq!(view.shown_items(), [0, 1, 2, 4]);
//! ```

mod source;

pub use source::{TreeSource, VecTree};

use std::any::Any;
use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::time::{Duration, Instant};

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, Vector, point, size};
use pushrod::input::gestures::KineticScroller;
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{Property, core_properties, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::list_view::{
    DEFAULT_ROW_HEIGHT, SelectionMode, TYPE_AHEAD_TIMEOUT, WHEEL_ROWS,
};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use pushrod_widgets::table_view::{DEFAULT_HEADER_HEIGHT, TableColumn};

/// The most items that `*`, or one call of [`TreeView::expand_all`], expands.  It keeps a tree
/// without an end, or a whole disk, from being loaded at once.
pub const EXPAND_ALL_LIMIT: usize = 500;

/// The name of the scroll bar part.
const SCROLL_PART: &str = "scroll";

/// The size of a view made by [`TreeView::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 200, h: 200 };

/// The width of the frame around the view.
const FRAME: u32 = 1;

/// The font size of the rows.
const FONT_SIZE: u16 = 13;

/// How much further right each level is.
const INDENT: i32 = 16;

/// Where the triangle of an item at the top level starts, from the left edge of its column.
const TRIANGLE_X: i32 = 5;

/// The width and height of a triangle.
const TRIANGLE: i32 = 8;

/// How far around a triangle a click still counts as on it.
const TRIANGLE_REACH: i32 = 4;

/// From the left edge of the triangle to the text.
const TEXT_X: i32 = 14;

/// The space between a cell's edge and its text.
const CELL_PADDING: i32 = 4;

/// Where a header's title starts, from the left edge of its column.
const TITLE_X: i32 = 5;

/// The space between a header's sort triangle and its right edge.
const SORT_MARGIN: i32 = 9;

/// How close to the right edge of a header a press resizes the column.
const GRIP: i32 = 5;

/// The color of the lines between the cells of a row.
const GRID: Color = Color::RGB(210, 210, 210);

/// The color of the box around the row the keyboard is on, while it is not selected.
const CURSOR: Color = Color::RGB(128, 128, 128);

/// How far the pointer moves before a press on a row becomes a drag.
const DRAG_DISTANCE: i32 = 4;

/// The thickness of the line that shows where a dragged item goes.
const LINE: i32 = 2;

/// The space between the insertion line and the right edge of the rows.
const LINE_MARGIN: i32 = 7;

/// How often the rows scroll by one while an item is dragged above or below them.
const DRAG_SCROLL: Duration = Duration::from_millis(60);

/// The backends' code for the `*` key of the numeric keypad (`SDLK_KP_MULTIPLY`).
const KEYPAD_STAR: Key = Key::Other(0x4000_0055);

/// The widget's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 3] = ["selection_mode", "row_height", "draggable"];

/// The payload fields of the events about one item.
const ITEM_FIELDS: &[PayloadField] = &[
    PayloadField::new("id", "WidgetId"),
    PayloadField::new("item", "u64"),
];

/// The events a tree view emits, for the registry.
pub(crate) const TREE_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "The selected items changed.",
        EventKind::SelectionChanged,
        &[],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "ItemExpanded",
        "The user expanded an item.",
        EventKind::Custom,
        ITEM_FIELDS,
    )
    .with_callback("on_expand"),
    EventInfo::new(
        "ItemCollapsed",
        "The user collapsed an item.",
        EventKind::Custom,
        ITEM_FIELDS,
    )
    .with_callback("on_collapse"),
    EventInfo::new(
        "ItemActivated",
        "An item was double-clicked, or Return was pressed.",
        EventKind::Custom,
        ITEM_FIELDS,
    )
    .with_callback("on_item_activate"),
    EventInfo::new(
        "ItemMoved",
        "The user dragged an item to another place.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("item", "u64"),
            PayloadField::new("parent", "Option<u64>"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_item_move"),
];

/// Payload of the custom event posted when the user expands an item.  Receive it with
/// [`TreeViewCallbacks::on_expand`], or with `Engine::on_custom::<ItemExpanded, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemExpanded {
    /// The tree view.
    pub id: WidgetId,
    /// The item, as its [`TreeSource`] numbers it.
    pub item: u64,
}

/// Payload of the custom event posted when the user collapses an item.  Receive it with
/// [`TreeViewCallbacks::on_collapse`], or with `Engine::on_custom::<ItemCollapsed, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemCollapsed {
    /// The tree view.
    pub id: WidgetId,
    /// The item, as its [`TreeSource`] numbers it.
    pub item: u64,
}

/// Payload of the custom event posted when the user double-clicks an item, or presses Return on
/// it.  Receive it with [`TreeViewCallbacks::on_item_activate`], or with
/// `Engine::on_custom::<ItemActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemActivated {
    /// The tree view.
    pub id: WidgetId,
    /// The item, as its [`TreeSource`] numbers it.
    pub item: u64,
}

/// Payload of the custom event posted after the user dragged an item to another place, and the
/// source moved it.  Receive it with [`TreeViewCallbacks::on_item_move`], or with
/// `Engine::on_custom::<ItemMoved, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemMoved {
    /// The tree view.
    pub id: WidgetId,
    /// The item moved, as its [`TreeSource`] numbers it.
    pub item: u64,
    /// The item it is in now, or `None` at the top level.
    pub parent: Option<u64>,
    /// Its position now among its parent's children.
    pub index: usize,
}

/// Payload of the custom event posted when the user sorts the tree with a click on a column's
/// header.  Receive it with `Engine::on_custom::<TreeSorted, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeSorted {
    /// The tree view.
    pub id: WidgetId,
    /// The column sorted by.
    pub column: usize,
    /// `true` for ascending order.
    pub ascending: bool,
}

/// Payload of the custom event posted when the user finishes dragging the edge of a column.
/// Receive it with `Engine::on_custom::<TreeColumnResized, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeColumnResized {
    /// The tree view.
    pub id: WidgetId,
    /// The column resized.
    pub column: usize,
    /// Its new width, in pixels.
    pub width: u32,
}

/// Registers tree view callbacks on an [`Engine`].  For changes of the selection, use
/// `Engine::on_selection_change`.
pub trait TreeViewCallbacks<S> {
    /// Registers a callback that runs each time the user expands an item.
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and the
    ///   item.
    fn on_expand<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static;

    /// Registers a callback that runs each time the user collapses an item.
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and the
    ///   item.
    fn on_collapse<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static;

    /// Registers a callback that runs each time the user double-clicks an item, or presses
    /// Return on it.  `Engine::on_activate` runs then too, but is not told the item.
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the view's ID, and the
    ///   item.
    fn on_item_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static;

    /// Registers a callback that runs each time the user moved an item by dragging it.
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and what was moved and
    ///   where to.
    fn on_item_move<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &ItemMoved) + 'static;
}

impl<S: 'static> TreeViewCallbacks<S> for Engine<S> {
    /// See [`TreeViewCallbacks::on_expand`].
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - The callback.
    fn on_expand<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static,
    {
        self.on_custom::<ItemExpanded, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, event.item);
            }
        });
    }

    /// See [`TreeViewCallbacks::on_collapse`].
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - The callback.
    fn on_collapse<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static,
    {
        self.on_custom::<ItemCollapsed, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, event.item);
            }
        });
    }

    /// See [`TreeViewCallbacks::on_item_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - The callback.
    fn on_item_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u64) + 'static,
    {
        self.on_custom::<ItemActivated, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, event.item);
            }
        });
    }

    /// See [`TreeViewCallbacks::on_item_move`].
    ///
    /// # Arguments
    ///
    /// * `id` - The tree view.
    /// * `callback` - The callback.
    fn on_item_move<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &ItemMoved) + 'static,
    {
        self.on_custom::<ItemMoved, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, event);
            }
        });
    }
}

/// Reads a selection mode by the name forms use.
///
/// # Arguments
///
/// * `name` - `single`, `range`, or `multiple`.
///
/// # Returns
///
/// The mode.
///
/// # Errors
///
/// [`Error::Property`] for any other name.
fn selection_mode_named(name: &str) -> Result<SelectionMode> {
    match name {
        "single" => Ok(SelectionMode::Single),
        "range" => Ok(SelectionMode::Range),
        "multiple" => Ok(SelectionMode::Multiple),
        _ => Err(Error::property(
            "selection_mode",
            "must be single, range, or multiple",
        )),
    }
}

/// An item that has a row: every item it is in is expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    item: u64,
    parent: Option<u64>,
    /// How many items it is in.
    depth: usize,
}

/// A press on a row that may become a drag.
#[derive(Debug, Clone, Copy)]
struct Drag {
    item: u64,
    /// The level of the item when it was pressed.
    depth: usize,
    /// Where the press was.
    start: Point,
    /// Where the pointer is.
    at: Point,
    /// Whether the pointer moved far enough.
    moving: bool,
    /// Where the item goes when dropped now.
    target: Option<Target>,
    /// The time since the rows last scrolled for the drag.
    waited: Duration,
}

/// A place a dragged item can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Target {
    parent: Option<u64>,
    /// The position among the parent's children, without the dragged item.
    index: usize,
    /// The row the line is above; the number of rows for the end.
    gap: usize,
    depth: usize,
}

/// A drag on the edge of a header.
#[derive(Debug, Clone, Copy)]
struct Resize {
    column: usize,
    start_x: i32,
    start_width: u32,
}

/// Which way a triangle points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrow {
    Right,
    Down,
    Up,
}

/// A list of items inside items, from a [`TreeSource`].
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod::paint::TextJustify;
/// use pushrod_extra_widgets::tree_view::{TreeView, VecTree};
/// use pushrod_widgets::table_view::TableColumn;
///
/// let tree = TreeView::new(VecTree::outline("Reports\n\tq3.txt\t12 KB\n\tq4.txt\t9 KB"))
///     .size(260, 120)
///     .column(TableColumn::new("Name", 170))
///     .column(TableColumn::new("Size", 70).align(TextJustify::Right))
///     .draggable(true);
///
/// assert_eq!(tree.columns().len(), 2);
/// assert_eq!(tree.shown_items(), [0]);
/// ```
pub struct TreeView {
    core: WidgetCore,
    parts: PartList,
    source: Box<dyn TreeSource>,
    font: Font,
    columns: Vec<TableColumn>,
    mode: SelectionMode,
    row_height: u32,
    draggable: bool,
    /// The items that have a row, top to bottom.
    rows: Vec<Row>,
    /// The source was reached through `source_mut`, so the rows may be out of date.
    stale: bool,
    expanded: HashSet<u64>,
    /// The selected items; each has a row.
    selected: HashSet<u64>,
    /// The item the keyboard is on.
    cursor: Option<u64>,
    /// The item a Shift extension starts from.
    anchor: Option<u64>,
    /// The selection changed in a way the application has not been told about.
    selection_unreported: bool,
    /// The first row in view.
    top: usize,
    reported_top: usize,
    scroll_moved: bool,
    /// The part of a row scrolled but not yet applied.
    remainder: f32,
    kinetic: KineticScroller,
    /// `Some((column, ascending))` once sorted.
    sort: Option<(usize, bool)>,
    resize: Option<Resize>,
    drag: Option<Drag>,
    search: String,
    searched_at: Option<Instant>,
}

impl fmt::Debug for TreeView {
    /// Formats the view's state; the source is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TreeView")
            .field("core", &self.core)
            .field("rows", &self.rows.len())
            .field("top", &self.top)
            .field("mode", &self.mode)
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl TreeView {
    /// Creates a view of the items in a source, all of them collapsed.
    ///
    /// It is 200 by 200 pixels, with 20-pixel rows, single selection, no columns, and no
    /// dragging.
    ///
    /// # Arguments
    ///
    /// * `source` - The items.
    ///
    /// # Returns
    ///
    /// The view.
    pub fn new(source: impl TreeSource) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::TOUCH
                | EventMask::TIMER
                | EventMask::KEYBOARD
                | EventMask::FOCUS,
        );

        let mut view = Self {
            core,
            parts: PartList::new(),
            source: Box::new(source),
            font: Font::default().with_size(FONT_SIZE),
            columns: Vec::new(),
            mode: SelectionMode::Single,
            row_height: DEFAULT_ROW_HEIGHT,
            draggable: false,
            rows: Vec::new(),
            stale: false,
            expanded: HashSet::new(),
            selected: HashSet::new(),
            cursor: None,
            anchor: None,
            selection_unreported: false,
            top: 0,
            reported_top: 0,
            scroll_moved: false,
            remainder: 0.0,
            kinetic: KineticScroller::default(),
            sort: None,
            resize: None,
            drag: None,
            search: String::new(),
            searched_at: None,
        };

        view.set_behavior(Behavior::FOCUSABLE);
        view.reload();
        view
    }

    /// Sets the view's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the view's size.  A height of the rows and 2 pixels more, for the frame, shows only
    /// whole rows.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets how many items can be selected, and how.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode; [`SelectionMode::Single`] by default.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self {
        self.set_selection_mode(mode);
        self
    }

    /// Sets the height of each row.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least 1.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn row_height(mut self, pixels: u32) -> Self {
        self.set_row_height(pixels);
        self
    }

    /// Adds a column, and shows the header.  The first column holds the tree; the others show the
    /// source's text for the item.
    ///
    /// # Arguments
    ///
    /// * `column` - The column.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn column(mut self, column: TableColumn) -> Self {
        self.columns.push(column);
        self.changed();
        self
    }

    /// Sets whether the user can drag items to another place.  The source does the moving: see
    /// [`TreeSource::move_item`] and [`TreeSource::can_move`].
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to allow it; `false` by default.
    ///
    /// # Returns
    ///
    /// The view, for chaining.
    #[must_use]
    pub fn draggable(mut self, on: bool) -> Self {
        self.set_draggable(on);
        self
    }

    /// Changes the selection mode.  When the new mode allows one item, only the first selected
    /// one stays selected.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.mode = mode;

        if mode == SelectionMode::Single
            && self.selected.len() > 1
            && let Some(first) = self.selected_items().first().copied()
        {
            self.selected = HashSet::from([first]);
            self.changed();
        }
    }

    /// Changes the height of each row.
    ///
    /// # Arguments
    ///
    /// * `pixels` - The height, at least 1.
    pub fn set_row_height(&mut self, pixels: u32) {
        self.row_height = pixels.max(1);
        self.changed();
    }

    /// Changes whether the user can drag items to another place.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to allow it.
    pub fn set_draggable(&mut self, on: bool) {
        self.draggable = on;
        self.cancel_drag();
    }

    /// Returns the columns, as the user has sized them.
    ///
    /// # Returns
    ///
    /// The columns, first the one with the tree; none in a view without a header.
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// Returns the source.
    ///
    /// # Returns
    ///
    /// The source as its own type, or `None` if it is of another type.
    pub fn source<T: TreeSource>(&self) -> Option<&T> {
        let any: &dyn Any = &*self.source;

        any.downcast_ref()
    }

    /// Returns the source to change its items.  The view reads them again before it draws; items
    /// that are still there stay expanded and selected.
    ///
    /// # Returns
    ///
    /// The source as its own type, or `None` if it is of another type.
    pub fn source_mut<T: TreeSource>(&mut self) -> Option<&mut T> {
        self.stale = true;
        self.changed();

        let any: &mut dyn Any = &mut *self.source;

        any.downcast_mut()
    }

    /// Reads the items again.  Call it when the data behind the source changed in a way that did
    /// not go through [`TreeView::source_mut`], such as files on a disk.
    pub fn refresh(&mut self) {
        self.stale = true;
        self.changed();
    }

    /// Returns the items that have a row, in view or not: those at the top level, and those in an
    /// expanded item.
    ///
    /// # Returns
    ///
    /// The items, top to bottom.
    pub fn shown_items(&self) -> Vec<u64> {
        self.rows.iter().map(|row| row.item).collect()
    }

    /// Returns whether an item is expanded.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it is, even inside a collapsed item.
    pub fn is_expanded(&self, item: u64) -> bool {
        self.expanded.contains(&item)
    }

    /// Expands an item.  One inside a collapsed item is shown expanded once that one is expanded
    /// too.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it was collapsed and has children.
    pub fn expand(&mut self, item: u64) -> bool {
        self.load();

        if self.expanded.contains(&item) || !self.source.has_children(item) {
            return false;
        }

        self.expanded.insert(item);

        if let Some(at) = self.row_of(item) {
            let known = self.rows.iter().map(|row| row.item).collect();
            let children = self.rows_in(Some(item), self.rows[at].depth + 1, known);

            self.rows.splice(at + 1..at + 1, children);
        }

        self.changed();
        true
    }

    /// Collapses an item.  If anything in it is selected, the item is selected instead.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it was expanded.
    pub fn collapse(&mut self, item: u64) -> bool {
        self.load();

        if !self.expanded.remove(&item) {
            return false;
        }

        if let Some(at) = self.row_of(item) {
            let end = self.end_of(at);
            let mut hidden_selection = false;

            for row in self.rows.drain(at + 1..end) {
                hidden_selection |= self.selected.remove(&row.item);

                for place in [&mut self.cursor, &mut self.anchor] {
                    if *place == Some(row.item) {
                        *place = Some(item);
                    }
                }
            }

            if hidden_selection {
                self.selected.insert(item);
            }
        }

        self.changed();
        true
    }

    /// Expands the collapsed items, those nearest the top level first, up to
    /// [`EXPAND_ALL_LIMIT`] of them; call it again to go on.
    ///
    /// # Returns
    ///
    /// The items that were expanded.
    pub fn expand_all(&mut self) -> Vec<u64> {
        self.load();

        let mut opened = Vec::new();
        let mut known = HashSet::new();
        let mut queue = VecDeque::from(self.source.children(None));

        while let Some(item) = queue.pop_front() {
            if !known.insert(item) || !self.source.has_children(item) {
                continue;
            }

            if !self.expanded.contains(&item) {
                if opened.len() == EXPAND_ALL_LIMIT {
                    break;
                }

                self.expanded.insert(item);
                opened.push(item);
            }

            queue.extend(self.source.children(Some(item)));
        }

        if !opened.is_empty() {
            self.reload();
        }

        opened
    }

    /// Returns the selected items.
    ///
    /// # Returns
    ///
    /// The items, top to bottom.
    pub fn selected_items(&self) -> Vec<u64> {
        self.rows
            .iter()
            .map(|row| row.item)
            .filter(|item| self.selected.contains(item))
            .collect()
    }

    /// Selects one item only, and scrolls to it.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it is selected; `false`, with nothing changed, if it has no row because it is
    /// inside a collapsed item, or does not exist.
    pub fn select(&mut self, item: u64) -> bool {
        self.load();

        let row = self.row_of(item);

        if let Some(row) = row {
            self.move_to(row, false);
        }

        row.is_some()
    }

    /// Replaces the selection, without scrolling.
    ///
    /// # Arguments
    ///
    /// * `items` - The items to select; none clears the selection.  Items without a row are left
    ///   out, and in single mode only the first counts.
    pub fn set_selected_items(&mut self, items: impl IntoIterator<Item = u64>) {
        self.load();

        let most = if self.mode == SelectionMode::Single {
            1
        } else {
            usize::MAX
        };
        let shown: HashSet<u64> = self.rows.iter().map(|row| row.item).collect();

        self.selected = items
            .into_iter()
            .filter(|item| shown.contains(item))
            .take(most)
            .collect();
        self.cursor = self.selected_items().first().copied();
        self.anchor = self.cursor;
        self.changed();
    }

    /// Returns where the row of an item is drawn.
    ///
    /// # Arguments
    ///
    /// * `item` - The item.
    ///
    /// # Returns
    ///
    /// The rectangle, relative to the view, or `None` if the row is out of view or the item has
    /// none.
    pub fn row_rect(&self, item: u64) -> Option<Rect> {
        let slot = self.row_of(item)?.checked_sub(self.first())?;

        (slot < self.visible_rows()).then(|| {
            self.place(Rect::new(
                FRAME as i32,
                self.slot_y(slot),
                self.content_width(),
                self.row_height,
            ))
        })
    }

    /// Schedules the view to be drawn, and its scroll bar to be brought up to date.
    fn changed(&mut self) {
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Reads the rows again if the source may have changed.
    fn load(&mut self) {
        if self.stale {
            self.reload();
        }
    }

    /// Reads the rows from the source, and drops what no longer has a row from the selection.
    fn reload(&mut self) {
        self.stale = false;
        self.rows = self.rows_in(None, 0, HashSet::new());

        let shown: HashSet<u64> = self.rows.iter().map(|row| row.item).collect();
        let before = self.selected.len();

        self.selected.retain(|item| shown.contains(item));
        self.selection_unreported |= self.selected.len() != before;
        self.cursor = self.cursor.filter(|item| shown.contains(item));
        self.anchor = self.anchor.filter(|item| shown.contains(item));
        self.changed();
    }

    /// Reads the rows inside an item: its children, and what is in those of them that are
    /// expanded.
    ///
    /// # Arguments
    ///
    /// * `parent` - The item, or `None` for the whole tree.
    /// * `depth` - The level of its children.
    /// * `known` - The items that have a row already.  They get no second one, so a source that
    ///   puts an item in itself does no harm.
    ///
    /// # Returns
    ///
    /// The rows, top to bottom.
    fn rows_in(&self, parent: Option<u64>, depth: usize, mut known: HashSet<u64>) -> Vec<Row> {
        let read = |parent: Option<u64>, depth: usize| {
            self.source
                .children(parent)
                .into_iter()
                .rev()
                .map(move |item| Row {
                    item,
                    parent,
                    depth,
                })
        };
        let mut rows = Vec::new();
        // The rows still to add, the next one last.
        let mut waiting: Vec<Row> = read(parent, depth).collect();

        while let Some(row) = waiting.pop() {
            if known.insert(row.item) {
                rows.push(row);

                if self.expanded.contains(&row.item) {
                    waiting.extend(read(Some(row.item), row.depth + 1));
                }
            }
        }

        rows
    }

    /// Finds the row of an item.
    fn row_of(&self, item: u64) -> Option<usize> {
        self.rows.iter().position(|row| row.item == item)
    }

    /// Returns the row after an item's row and everything in it.
    fn end_of(&self, row: usize) -> usize {
        let depth = self.rows[row].depth;

        self.rows[row + 1..]
            .iter()
            .position(|other| other.depth <= depth)
            .map_or(self.rows.len(), |count| row + 1 + count)
    }

    // ---- Geometry: worked out left to right, and mirrored by `place` and `local` ----

    /// Mirrors a rectangle in a right-to-left view.
    fn place(&self, rect: Rect) -> Rect {
        if self.is_rtl() {
            let x = self.get_size().w as i32 - rect.x - rect.w as i32;

            Rect::new(x, rect.y, rect.w, rect.h)
        } else {
            rect
        }
    }

    /// Turns a position in the window into one in the view, mirrored in a right-to-left view.
    fn local(&self, position: Point, ctx: &EventCtx) -> Point {
        let origin = ctx.origin();

        self.mirrored(point(position.x - origin.x, position.y - origin.y))
    }

    /// Mirrors a position in a right-to-left view.
    fn mirrored(&self, at: Point) -> Point {
        if self.is_rtl() {
            point(self.get_size().w as i32 - 1 - at.x, at.y)
        } else {
            at
        }
    }

    /// Returns the height of the header; 0 without columns.
    fn header_height(&self) -> u32 {
        if self.columns.is_empty() {
            0
        } else {
            DEFAULT_HEADER_HEIGHT
        }
    }

    /// Returns the top of a row in view, the first being 0.
    fn slot_y(&self, slot: usize) -> i32 {
        (FRAME + self.header_height()) as i32 + (slot as u32 * self.row_height) as i32
    }

    /// Returns how many rows fit, at least 1.
    fn visible_rows(&self) -> usize {
        let room = self
            .get_size()
            .h
            .saturating_sub(2 * FRAME + self.header_height());

        ((room / self.row_height) as usize).max(1)
    }

    /// Returns the last row that can be the first in view.
    fn max_top(&self) -> usize {
        self.rows.len().saturating_sub(self.visible_rows())
    }

    /// Returns the first row in view.
    fn first(&self) -> usize {
        self.top.min(self.max_top())
    }

    /// Returns whether there are more rows than fit, so the scroll bar is shown.
    fn bar_shown(&self) -> bool {
        self.max_top() > 0
    }

    /// Returns the width of the rows: up to the frame, or the scroll bar.
    fn content_width(&self) -> u32 {
        let right = if self.bar_shown() {
            DEFAULT_THICKNESS
        } else {
            FRAME
        };

        self.get_size().w.saturating_sub(FRAME + right)
    }

    /// Returns the columns' left edges and widths.  Without columns, one takes all the room.
    fn slots(&self) -> Vec<(i32, u32)> {
        if self.columns.is_empty() {
            return vec![(FRAME as i32, self.content_width())];
        }

        let mut x = FRAME as i32;

        self.columns
            .iter()
            .map(|column| {
                let slot = (x, column.width);

                x = x.saturating_add_unsigned(column.width);
                slot
            })
            .collect()
    }

    /// Finds the row at a position.
    fn row_at(&self, at: Point) -> Option<usize> {
        let slot = (at.y - self.slot_y(0)).div_euclid(self.row_height as i32);
        let slot = usize::try_from(slot).ok()?;
        let row = self.first() + slot;
        let inside = (0..self.content_width() as i32).contains(&(at.x - FRAME as i32));

        (inside && slot < self.visible_rows() && row < self.rows.len()).then_some(row)
    }

    /// Returns where the triangle of a row at a level starts.
    fn triangle_x(depth: usize) -> i32 {
        let indent = i32::try_from(depth).unwrap_or(i32::MAX);

        (FRAME as i32 + TRIANGLE_X).saturating_add(indent.saturating_mul(INDENT))
    }

    /// Returns whether a position in a row is on its triangle.
    fn on_triangle(&self, row: Row, at: Point) -> bool {
        let x = at.x - Self::triangle_x(row.depth);

        (-TRIANGLE_REACH..TRIANGLE + TRIANGLE_REACH).contains(&x)
            && self.source.has_children(row.item)
    }

    /// Finds the header at a position, and whether the position is on its right edge: the edge in
    /// view, for a column that goes on past the rows.
    fn header_at(&self, at: Point) -> Option<(usize, bool)> {
        let right = (FRAME + self.content_width()) as i32;

        if !(FRAME as i32..self.slot_y(0)).contains(&at.y) || at.x >= right {
            return None;
        }

        self.slots().iter().enumerate().find_map(|(i, &(x, w))| {
            let end = x.saturating_add_unsigned(w).min(right);

            (x..end)
                .contains(&at.x)
                .then_some((i, at.x >= end.saturating_sub(GRIP)))
        })
    }

    // ---- Scrolling ----

    /// Scrolls to make a row the first in view, and says so.
    ///
    /// # Returns
    ///
    /// `true` if the view moved.
    fn scroll_to(&mut self, top: i64, ctx: &mut EventCtx) -> bool {
        let top = top.clamp(0, self.max_top() as i64) as usize;

        if top == self.first() {
            return false;
        }

        self.top = top;
        self.changed();
        self.report_top(ctx);
        true
    }

    /// Scrolls by a part of a row or more; parts count once they add up to a row.
    ///
    /// # Returns
    ///
    /// `false` if the view is at that end already.
    fn scroll_by(&mut self, rows: f32, ctx: &mut EventCtx) -> bool {
        let first = self.first();

        if !(rows > 0.0 && first < self.max_top() || rows < 0.0 && first > 0) {
            self.remainder = 0.0;
            return false;
        }

        self.remainder += rows;

        let whole = self.remainder.trunc();

        self.remainder -= whole;
        self.scroll_to(first as i64 + whole as i64, ctx);
        self.aim();
        true
    }

    /// Scrolls the least needed to bring a row into view.
    fn reveal(&mut self, row: usize) {
        let first = self.first();
        let visible = self.visible_rows();

        self.top = first.clamp((row + 1).saturating_sub(visible), row);
        self.changed();
    }

    /// Emits `ViewportChanged` if the first row in view is not the one last told.
    fn report_top(&mut self, ctx: &mut EventCtx) {
        let first = self.first();

        if self.reported_top != first {
            self.reported_top = first;
            ctx.emit(Event::ViewportChanged {
                id: self.get_id(),
                offset: point(0, i32::try_from(first).unwrap_or(i32::MAX)),
            });
        }
    }

    // ---- Selection ----

    /// Selects from the anchor to a row.
    fn extend_to(&mut self, row: usize) {
        let from = self.anchor.and_then(|item| self.row_of(item));
        let from = from.unwrap_or(row);

        self.selected = self.rows[from.min(row)..=from.max(row)]
            .iter()
            .map(|row| row.item)
            .collect();
    }

    /// Goes to a row and selects it, or with `extend` selects up to it, and scrolls to it.
    fn move_to(&mut self, row: usize, extend: bool) {
        let item = self.rows[row].item;

        if extend && self.mode != SelectionMode::Single {
            self.extend_to(row);
        } else {
            self.selected = HashSet::from([item]);
            self.anchor = Some(item);
        }

        self.cursor = Some(item);
        self.reveal(row);
    }

    /// Applies a click on a row to the selection.
    fn click(&mut self, row: usize, modifiers: Modifiers) {
        let extend = modifiers.contains(Modifiers::SHIFT);
        let toggle = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);

        if !extend && toggle && self.mode == SelectionMode::Multiple {
            let item = self.rows[row].item;

            if !self.selected.remove(&item) {
                self.selected.insert(item);
            }

            self.anchor = Some(item);
            self.cursor = Some(item);
            self.reveal(row);
        } else {
            self.move_to(row, extend);
        }
    }

    /// Emits `SelectionChanged` if the selection is not what it was.
    fn report_selection(&self, before: &HashSet<u64>, ctx: &mut EventCtx) {
        if self.selected != *before {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    // ---- What the user does ----

    /// Posts an event to the application.
    fn post<T: Any>(&self, event: T, ctx: &mut EventCtx) {
        ctx.post(EventTarget::ApplicationOnly, event);
    }

    /// Expands an item for the user.
    fn user_expand(&mut self, item: u64, ctx: &mut EventCtx) {
        if self.expand(item) {
            let id = self.get_id();

            self.post(ItemExpanded { id, item }, ctx);
        }
    }

    /// Expands or collapses an item for the user.
    fn user_toggle(&mut self, item: u64, ctx: &mut EventCtx) {
        let before = self.selected.clone();

        if self.collapse(item) {
            let id = self.get_id();

            self.post(ItemCollapsed { id, item }, ctx);
            self.report_selection(&before, ctx);
        } else {
            self.user_expand(item, ctx);
        }
    }

    /// Activates an item for the user.
    fn activate(&self, item: u64, ctx: &mut EventCtx) {
        let id = self.get_id();

        self.post(ItemActivated { id, item }, ctx);
        ctx.emit(Event::Activated { id });
    }

    /// Handles a press of the left button.
    fn press(&mut self, at: Point, count: u8, ctx: &mut EventCtx) {
        self.load();
        self.cancel_drag();
        self.resize = None;
        self.kinetic.stop();

        if let Some((column, on_edge)) = self.header_at(at) {
            if on_edge {
                self.resize = Some(Resize {
                    column,
                    start_x: at.x,
                    start_width: self.columns[column].width,
                });
            } else if self.columns[column].sortable {
                self.sort_by(column, ctx);
            }

            return;
        }

        let Some(index) = self.row_at(at) else {
            return;
        };
        let row = self.rows[index];

        if self.on_triangle(row, at) {
            self.user_toggle(row.item, ctx);
            return;
        }

        let before = self.selected.clone();

        self.click(index, ctx.modifiers());
        self.report_selection(&before, ctx);

        if count >= 2 {
            self.activate(row.item, ctx);
        } else if self.draggable {
            self.drag = Some(Drag {
                item: row.item,
                depth: row.depth,
                start: at,
                at,
                moving: false,
                target: None,
                waited: Duration::ZERO,
            });
        }
    }

    /// Sorts by a column: ascending, or the other way when it is sorted by the column already.
    fn sort_by(&mut self, column: usize, ctx: &mut EventCtx) {
        let ascending = self.sort != Some((column, true));
        let id = self.get_id();

        self.sort = Some((column, ascending));
        self.source.sort(column, ascending);
        self.reload();
        self.post(
            TreeSorted {
                id,
                column,
                ascending,
            },
            ctx,
        );
    }

    /// Follows the pointer with the column edge or the item being dragged.
    ///
    /// # Returns
    ///
    /// `true` if something is being dragged.
    fn follow(&mut self, at: Point, ctx: &mut EventCtx) -> bool {
        if let Some(resize) = self.resize {
            let column = &mut self.columns[resize.column];
            let width = i64::from(resize.start_width) + i64::from(at.x - resize.start_x);

            column.width = width.clamp(i64::from(column.min_width), i64::from(u16::MAX)) as u32;
            self.changed();
            return true;
        }

        let Some(drag) = &mut self.drag else {
            return false;
        };
        let far = (at.x - drag.start.x).abs() >= DRAG_DISTANCE
            || (at.y - drag.start.y).abs() >= DRAG_DISTANCE;

        drag.at = at;
        drag.moving |= far;

        if drag.moving {
            self.aim();
            ctx.request_animation();
        }

        true
    }

    /// Ends the drag of a column edge, or drops the item being dragged.
    fn release(&mut self, ctx: &mut EventCtx) {
        let id = self.get_id();

        if let Some(Resize {
            column,
            start_width,
            ..
        }) = self.resize.take()
        {
            let width = self.columns[column].width;

            if width != start_width {
                self.post(TreeColumnResized { id, column, width }, ctx);
            }
        }

        if let Some(drag) = self.drag.take() {
            self.changed();

            if let Some(target) = drag.target {
                self.drop_item(drag.item, target, ctx);
            }
        }
    }

    /// Moves the dragged item to where it was dropped, unless that is where it was.
    fn drop_item(&mut self, item: u64, target: Target, ctx: &mut EventCtx) {
        let Target { parent, index, .. } = target;
        let Some(row) = self.row_of(item) else {
            return;
        };
        let old = self.rows[..row]
            .iter()
            .filter(|other| other.parent == self.rows[row].parent)
            .count();

        if (self.rows[row].parent, old) == (parent, index)
            || !self.source.move_item(item, parent, index)
        {
            return;
        }

        // Open the parent first, so the item keeps a row, and with it its selection.
        let opened = parent.filter(|&parent| self.expanded.insert(parent));
        let id = self.get_id();

        self.reload();

        if let Some(item) = opened {
            self.post(ItemExpanded { id, item }, ctx);
        }

        if let Some(row) = self.row_of(item) {
            self.reveal(row);
        }

        self.post(
            ItemMoved {
                id,
                item,
                parent,
                index,
            },
            ctx,
        );
    }

    /// Forgets the drag of an item.
    ///
    /// # Returns
    ///
    /// `true` if an item was being dragged.
    fn cancel_drag(&mut self) -> bool {
        let moving = self.drag.take().is_some_and(|drag| drag.moving);

        if moving {
            self.changed();
        }

        moving
    }

    /// Works out where the item being dragged goes when dropped now.
    fn aim(&mut self) {
        let Some(drag) = self.drag.filter(|drag| drag.moving) else {
            return;
        };
        let target = self.target_of(&drag);

        if target != drag.target {
            if let Some(drag) = &mut self.drag {
                drag.target = target;
            }

            self.set_invalidated(true);
        }
    }

    /// Finds the place for an item being dragged: between the two rows nearest the pointer, at
    /// the level the item had, plus one for each [`INDENT`] the pointer moved to the right.  The
    /// rows around the place, and the source, limit the level.
    fn target_of(&self, drag: &Drag) -> Option<Target> {
        let from = self.row_of(drag.item)?;
        let end = self.end_of(from);
        let height = self.row_height as i32;
        let slot = (drag.at.y - self.slot_y(0) + height / 2).div_euclid(height);
        let slot = (slot.max(0) as usize).min(self.visible_rows());
        let gap = (self.first() + slot).min(self.rows.len());
        // The rows before and after the place, once the item and what is in it are gone.
        let (before, after) = if (from..=end).contains(&gap) {
            (&self.rows[..from], self.rows.get(end))
        } else {
            (&self.rows[..gap], self.rows.get(gap))
        };
        let moved = from..end;
        // Among its own children it stays where it is, so the line shows there.
        let gap = if moved.contains(&gap) { from } else { gap };
        let deepest = before.last().map_or(0, |row| row.depth + 1);
        let highest = after.map_or(0, |row| row.depth).min(deepest);
        let steps = f64::from(drag.at.x - drag.start.x) / f64::from(INDENT);
        let wanted = drag.depth as i64 + steps.round() as i64;

        (highest..=deepest)
            .filter_map(|depth| {
                // The item one level up that the place is in.
                let parent = match depth.checked_sub(1) {
                    Some(up) => Some(before.iter().rposition(|row| row.depth == up)?),
                    None => None,
                };
                let start = parent.map_or(0, |parent| parent + 1);
                let parent = parent.map(|parent| self.rows[parent].item);

                if !self.source.can_move(drag.item, parent) {
                    return None;
                }

                let index = match parent {
                    // Its children have no rows to count: the item goes after them.
                    Some(parent) if !self.expanded.contains(&parent) => {
                        self.source.children(Some(parent)).len()
                    }
                    _ => (start..before.len())
                        .filter(|i| self.rows[*i].depth == depth && !moved.contains(i))
                        .count(),
                };

                Some(Target {
                    parent,
                    index,
                    gap,
                    depth,
                })
            })
            .min_by_key(|target| (target.depth as i64 - wanted).abs())
    }

    /// Scrolls the rows, one at a time, while an item is dragged above or below them.
    fn drag_scroll(&mut self, elapsed: Duration, ctx: &mut EventCtx) {
        let bottom = self.slot_y(self.visible_rows());
        let top = self.slot_y(0);
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.moving) else {
            return;
        };
        let rows = if drag.at.y < top {
            -1
        } else if drag.at.y >= bottom {
            1
        } else {
            drag.waited = Duration::ZERO;
            return;
        };

        drag.waited += elapsed;

        if drag.waited >= DRAG_SCROLL {
            drag.waited = Duration::ZERO;
            self.scroll_to(self.first() as i64 + rows, ctx);
            self.aim();
        }

        ctx.request_animation();
    }

    /// Handles a key.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the view used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);

        if key == Key::Escape {
            return if self.cancel_drag() {
                Propagation::Stop
            } else {
                Propagation::Continue
            };
        }

        if modifiers.contains(Modifiers::ALT) {
            return Propagation::Continue;
        }

        self.load();

        let Some(last) = self.rows.len().checked_sub(1) else {
            return Propagation::Continue;
        };
        let current = self.cursor.and_then(|item| self.row_of(item));
        let page = self.visible_rows().saturating_sub(1).max(1);
        let before = self.selected.clone();
        let star = match key {
            KEYPAD_STAR | Key::Char('*') => true,
            // Keys are named by what they type without Shift: * is on 8, or on + in Europe.
            Key::Char('8' | '+') => shift,
            _ => false,
        };
        // Right to left, a closed triangle points to the left, and so does the key that opens it.
        let (open, close) = if self.is_rtl() {
            (Key::Left, Key::Right)
        } else {
            (Key::Right, Key::Left)
        };
        let target = match key {
            _ if star && !command => {
                let id = self.get_id();

                for item in self.expand_all() {
                    self.post(ItemExpanded { id, item }, ctx);
                }

                return Propagation::Stop;
            }
            Key::Char('a') if command && self.mode != SelectionMode::Single => {
                self.selected = self.rows.iter().map(|row| row.item).collect();
                self.changed();
                None
            }
            Key::Char(c) if !command => return self.type_ahead(c, current, ctx),
            Key::Return | Key::KpEnter => {
                let Some(row) = current else {
                    return Propagation::Continue;
                };

                self.activate(self.rows[row].item, ctx);
                None
            }
            Key::Up => Some(current.map_or(last, |row| row.saturating_sub(1))),
            Key::Down => Some(current.map_or(0, |row| (row + 1).min(last))),
            Key::PageUp => Some(current.unwrap_or(0).saturating_sub(page)),
            Key::PageDown => Some((current.unwrap_or(0) + page).min(last)),
            Key::Home => Some(0),
            Key::End => Some(last),
            _ if (key == open || key == close) && !command => {
                let Some(index) = current else {
                    return Propagation::Continue;
                };
                let row = self.rows[index];
                // An item that lost its children stays in `expanded`, but has nothing to close.
                let expanded =
                    self.expanded.contains(&row.item) && self.source.has_children(row.item);

                if key == open && !expanded {
                    self.user_expand(row.item, ctx);
                    return Propagation::Stop;
                } else if key == close && expanded {
                    self.user_toggle(row.item, ctx);
                    return Propagation::Stop;
                } else if key == open {
                    self.rows
                        .get(index + 1)
                        .filter(|next| next.depth > row.depth)
                        .map(|_| index + 1)
                } else {
                    row.parent.and_then(|parent| self.row_of(parent))
                }
            }
            _ => return Propagation::Continue,
        };

        if let Some(row) = target {
            let extend = shift && key != open && key != close;

            self.move_to(row, extend);
            self.report_top(ctx);
        }

        self.report_selection(&before, ctx);
        Propagation::Stop
    }

    /// Goes to the next row that starts with the characters typed in quick succession.
    fn type_ahead(&mut self, c: char, current: Option<usize>, ctx: &mut EventCtx) -> Propagation {
        let now = Instant::now();

        if self
            .searched_at
            .is_none_or(|at| now.duration_since(at) > TYPE_AHEAD_TIMEOUT)
        {
            self.search.clear();
        }

        self.searched_at = Some(now);
        self.search.extend(c.to_lowercase());

        // The first character looks from the next row; more refine the search from this one.
        let first = self.search.chars().count() == 1;
        let start = current.map_or(0, |row| row + usize::from(first));
        let count = self.rows.len();
        let found = (0..count).map(|k| (start + k) % count).find(|&row| {
            self.source
                .text(self.rows[row].item, 0)
                .to_lowercase()
                .starts_with(&self.search)
        });
        let Some(row) = found else {
            return Propagation::Continue;
        };
        let before = self.selected.clone();

        self.move_to(row, false);
        self.report_top(ctx);
        self.report_selection(&before, ctx);
        Propagation::Stop
    }

    // ---- Drawing ----

    /// Draws a triangle in an 8 by 8 pixel box, mirrored in a right-to-left view.
    fn paint_triangle(&self, p: &mut dyn Painter, x: i32, y: i32, arrow: Arrow, color: Color) {
        for step in 0..TRIANGLE {
            let inset = step / 2;
            let length = (TRIANGLE - 2 * inset) as u32;
            let bar = match arrow {
                Arrow::Right => Rect::new(x + step, y + inset, 1, length),
                Arrow::Down => Rect::new(x + inset, y + step, length, 1),
                Arrow::Up => Rect::new(x + inset, y + TRIANGLE - 1 - step, length, 1),
            };

            p.fill_rect(self.place(bar), color);
        }
    }

    /// Draws text from one edge to another in a row or the header.
    fn paint_text(
        &self,
        p: &mut dyn Painter,
        style: &TextStyle,
        color: Color,
        text: &str,
        (left, right): (i32, i32),
        (top, height): (i32, u32),
    ) {
        if right > left {
            let bounds = self.place(Rect::new(left, top, (right - left) as u32, height));

            paint::text(p, bounds, style, color, text, Truncate::End);
        }
    }

    /// Draws the header: a title for each column, and a triangle on the one sorted by.
    fn paint_header(&self, p: &mut dyn Painter, font: &Font, ink: Color) {
        let top = FRAME as i32;
        let height = self.header_height();
        let bottom = top + height as i32 - 1;

        for (i, (column, (x, width))) in self.columns.iter().zip(self.slots()).enumerate() {
            let style = TextStyle::new(font.clone(), ink, column.align);
            let right = x + width as i32;
            let mut end = right - CELL_PADDING;

            if let Some((_, ascending)) = self.sort.filter(|&(sorted, _)| sorted == i) {
                let arrow = if ascending { Arrow::Up } else { Arrow::Down };
                let left = right - SORT_MARGIN - TRIANGLE;
                let y = top + (height as i32 - TRIANGLE) / 2;

                self.paint_triangle(p, left, y, arrow, ink);
                end = left - CELL_PADDING;
            }

            self.paint_text(
                p,
                &style,
                ink,
                &column.title,
                (x + TITLE_X, end),
                (top, height),
            );
            p.fill_rect(self.place(Rect::new(right - 1, top, 1, height)), ink);
        }

        let line = Rect::new(FRAME as i32, bottom, self.content_width(), 1);

        p.fill_rect(self.place(line), ink);
    }

    /// Draws one row.
    fn paint_row(&self, p: &mut dyn Painter, row: Row, y: i32, font: &Font, ink: Color) {
        let selected = self.selected.contains(&row.item);
        let color = if selected { Color::WHITE } else { ink };
        let height = self.row_height;
        let band = self.place(Rect::new(FRAME as i32, y, self.content_width(), height));
        let content_end = (FRAME + self.content_width()) as i32;

        if selected {
            p.fill_rect(band, Color::BLACK);
        }

        for (i, (x, width)) in self.slots().into_iter().enumerate() {
            if x >= content_end {
                break;
            }

            let right = x.saturating_add_unsigned(width).min(content_end);
            let end = right - CELL_PADDING;
            let align = self.columns.get(i).map_or(TextJustify::Left, |c| c.align);
            let mut left = x + CELL_PADDING;
            let mut style = TextStyle::new(font.clone(), color, align);

            if i == 0 {
                let triangle = Self::triangle_x(row.depth);

                if triangle + TRIANGLE <= end && self.source.has_children(row.item) {
                    let top = y + (height as i32 - TRIANGLE) / 2;

                    if self.expanded.contains(&row.item) {
                        self.paint_triangle(p, triangle, top + 1, Arrow::Down, color);
                    } else {
                        self.paint_triangle(p, triangle, top, Arrow::Right, color);
                    }
                }

                left = triangle.saturating_add(TEXT_X);
                style.justification = TextJustify::Left;
            }

            let text = self.source.text(row.item, i);

            self.paint_text(p, &style, color, &text, (left, end), (y, height));

            if !selected && !self.columns.is_empty() {
                p.fill_rect(self.place(Rect::new(right - 1, y, 1, height)), GRID);
            }
        }

        // As the focus outline, the box shows only once the keyboard is used.
        let state = self.state();
        let focused =
            state.contains(VisualState::FOCUSED) && !state.contains(VisualState::FOCUS_HIDDEN);

        if focused && self.cursor == Some(row.item) {
            paint::border_rect(p, band, if selected { Color::WHITE } else { CURSOR }, 1);
        }
    }

    /// Returns the line that shows where the dragged item goes.
    fn insertion_line(&self) -> Option<Rect> {
        let target = self.drag?.target?;
        let slot = target.gap.checked_sub(self.first())?;
        let mut y = self.slot_y(slot);
        let on_selected = self
            .rows
            .get(target.gap)
            .is_some_and(|row| self.selected.contains(&row.item));

        // Keep off a selected row, which is black too, and inside the frame.
        if on_selected || slot >= self.visible_rows() {
            y -= LINE;
        }

        // Half an indent before the triangle the item would have, under its parent's text.
        let x = Self::triangle_x(target.depth) - LINE;
        let end = (FRAME + self.content_width()) as i32 - LINE_MARGIN;

        (end > x).then(|| self.place(Rect::new(x, y, (end - x) as u32, LINE as u32)))
    }
}

impl Widget for TreeView {
    /// Returns the view's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the view's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Keeps the focus outline black: the view is never drawn inverted.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then `selection_mode`, `row_height`,
    /// and `draggable`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let mode = match self.mode {
            SelectionMode::Range => "range",
            SelectionMode::Multiple => "multiple",
            _ => "single",
        };

        list.push(Property::text("selection_mode", mode));
        list.push(Property::int("row_height", i64::from(self.row_height)));
        list.push(Property::bool("draggable", self.draggable));
        list
    }

    /// Sets a property by name: one of [`Widget::properties`].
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
    /// [`Error::Property`] for an unknown property, or a value it cannot have.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match (name, value) {
            ("selection_mode", PropertyValue::Text(mode)) => {
                let mode = selection_mode_named(mode)?;

                track(self, |view| view.set_selection_mode(mode))
            }
            ("row_height", PropertyValue::Int(n)) if (1..=i64::from(u16::MAX)).contains(n) => {
                track(self, |view| view.set_row_height(*n as u32))
            }
            ("row_height", PropertyValue::Int(_)) => {
                Err(Error::property("row_height", "must be a positive number"))
            }
            ("draggable", PropertyValue::Bool(on)) => track(self, |view| view.set_draggable(*on)),
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the view for assistive technology: a group whose value is the selected items.
    ///
    /// # Returns
    ///
    /// The role, value, and actions.
    fn accessibility(&self) -> AccessInfo {
        let value: Vec<String> = self
            .selected_items()
            .into_iter()
            .map(|item| self.source.text(item, 0))
            .collect();

        AccessInfo::of(self, Role::Group).with_value(value.join(", "))
    }

    /// Draws the header and the rows in view flat: white, with a one-pixel frame, selected rows
    /// inverted, and a line where a dragged item goes.  A foreground, background, or font set with
    /// [`Widget::set_style`] replaces the view's.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the view.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let ink = style.foreground.unwrap_or(Color::BLACK);
        let font = style.font.as_ref().map_or(&self.font, |style| &style.font);
        let extent = self.get_size();
        let content = Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.content_width(),
            extent.h.saturating_sub(2 * FRAME),
        );

        paint::fill(p, style.background.unwrap_or(Color::WHITE));
        p.clip(Some(self.place(content)));

        if !self.columns.is_empty() {
            self.paint_header(p, font, ink);
        }

        let shown = self.rows.iter().skip(self.first());

        for (slot, row) in shown.take(self.visible_rows()).enumerate() {
            self.paint_row(p, *row, self.slot_y(slot), font, ink);
        }

        if let Some(line) = self.insertion_line() {
            p.fill_rect(line, ink);
        }

        p.clip(None);
        paint::border(p, extent, Color::BLACK, FRAME as u8);
    }

    /// Shows what a drag does: the column-resize pointer on the edge of a header, and while an
    /// item is dragged, whether it can be dropped.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the view.
    ///
    /// # Returns
    ///
    /// The shape, or `None` for the parent's.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        if let Some(drag) = self.drag.filter(|drag| drag.moving) {
            return Some(match drag.target {
                Some(_) => PointerShape::Move,
                None => PointerShape::NoDrop,
            });
        }

        let on_edge = self.resize.is_some()
            || self
                .header_at(self.mirrored(at))
                .is_some_and(|(_, on_edge)| on_edge);

        on_edge.then_some(PointerShape::ColumnResize)
    }

    /// Handles clicks and drags on the rows and the header, scrolling, and the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the view's events, and gives the view's position and the modifier keys.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the view used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();
        let used = match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if *id == me => {
                self.press(self.local(*position, ctx), *count, ctx);
                true
            }
            Event::PointerMoved { id, position } if *id == me => {
                self.follow(self.local(*position, ctx), ctx)
            }
            Event::PointerReleased {
                id,
                button: MouseButton::Left,
                ..
            } if *id == me => {
                self.release(ctx);
                true
            }
            Event::Scrolled { precise, .. } => {
                let rows = -precise.y * WHEEL_ROWS as f32;
                let moved = self.scroll_by(rows, ctx);

                if moved {
                    self.kinetic
                        .scrolled(Vector::new(0.0, rows * self.row_height as f32));
                    ctx.request_animation();
                }

                moved
            }
            Event::Touch { .. } | Event::Tick { .. } => {
                let pixels = if let Event::Tick { elapsed } = event {
                    self.drag_scroll(*elapsed, ctx);
                    self.kinetic.tick(*elapsed, ctx.reduced_motion())
                } else {
                    self.kinetic.touch(event)
                };
                let moved = pixels
                    .is_some_and(|pixels| self.scroll_by(pixels.y / self.row_height as f32, ctx));

                if pixels.is_some() && !moved {
                    self.kinetic.stop();
                }

                if self.kinetic.is_active() {
                    ctx.request_animation();
                }

                moved
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me => return self.key(*key, *modifiers, ctx),
            Event::FocusLost { .. } => {
                self.cancel_drag();
                false
            }
            _ => false,
        };

        if used {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    /// Returns the view as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the view as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for TreeView {
    /// Creates the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(SCROLL_PART, ScrollBar::vertical());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: only `"scroll"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Mirrors the scroll bar in a right-to-left view: it moves to the left edge.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the scroll bar along the right edge, as tall as the view, so its border shares the
    /// frame.
    ///
    /// # Returns
    ///
    /// The scroll bar and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let frame = self.get_size();
        let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

        self.parts
            .get(SCROLL_PART)
            .map(|id| (id, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h)))
            .into_iter()
            .collect()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. })
            && self.parts.name_of(part) == Some(SCROLL_PART)
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Reads the source again if it changed, follows the scroll bar if the user moved it, and
    /// shows on the scroll bar what is in view.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the scroll bar.
    /// * `ctx` - Queues `SelectionChanged` and `ViewportChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.load();

        let Some(id) = self.parts.get(SCROLL_PART) else {
            return;
        };
        let max = self.max_top();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.top = (bar.get_value() * max as f64).round() as usize;
            self.set_invalidated(true);
        }

        self.top = self.first();

        if let Some(bar) = cache.get_mut(id)
            && bar.is_hidden() == self.bar_shown()
        {
            bar.set_hidden(!self.bar_shown());
        }

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            bar.set_proportion(self.visible_rows() as f64, self.rows.len().max(1) as f64);

            if max == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(1.0 / max as f64);

                if (bar.get_value() * max as f64).round() as usize != self.top {
                    bar.set_value(self.top as f64 / max as f64);
                }
            }
        }

        if std::mem::take(&mut self.selection_unreported) {
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }

        self.report_top(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tree of the mockup, expanded: Documents 0, Letters 1, Reports 2, q3.txt 3, q4.txt 4,
    /// Pictures 5.
    fn open_tree() -> TreeView {
        let source =
            VecTree::outline("Documents\n\tLetters\n\tReports\n\t\tq3.txt\n\t\tq4.txt\nPictures");
        let mut view = TreeView::new(source).size(196, 122);

        view.expand_all();
        view
    }

    /// Returns where an item goes when dragged from its row to the top of another row, or the
    /// end, and sideways: the parent, the position, and the level.
    fn aimed(view: &TreeView, item: u64, gap: i32, dx: i32) -> Option<(Option<u64>, usize, usize)> {
        let row = view.row_of(item)?;
        let start = point(60, view.slot_y(row) + 10);
        let drag = Drag {
            item,
            depth: view.rows[row].depth,
            start,
            at: point(start.x + dx, view.slot_y(0) + gap * 20 + 2),
            moving: true,
            target: None,
            waited: Duration::ZERO,
        };

        view.target_of(&drag)
            .map(|target| (target.parent, target.index, target.depth))
    }

    #[test]
    fn rows_follow_what_is_expanded() {
        let mut view = open_tree();

        assert_eq!(view.shown_items(), [0, 1, 2, 3, 4, 5]);
        assert!(view.collapse(0));
        assert!(!view.collapse(0));
        assert_eq!(view.shown_items(), [0, 5]);
        // Reports is still expanded inside.
        assert!(view.is_expanded(2));
        assert!(view.expand(0));
        assert_eq!(view.shown_items(), [0, 1, 2, 3, 4, 5]);
        assert!(!view.expand(5), "nothing in it");
    }

    #[test]
    fn collapsing_selects_the_item_that_hid_the_selection() {
        let mut view = open_tree();

        assert!(view.select(4));
        view.collapse(0);
        assert_eq!(view.selected_items(), [0]);
        assert_eq!(view.cursor, Some(0));
        assert!(!view.select(4), "it has no row");
        assert_eq!(view.selected_items(), [0]);
    }

    #[test]
    fn a_place_between_rows_keeps_the_level_the_rows_allow() {
        let view = open_tree();

        // The mockup: q4.txt dropped under Documents becomes its first child.
        assert_eq!(aimed(&view, 4, 1, 0), Some((Some(0), 0, 1)));
        // Above q3.txt it only changes places.
        assert_eq!(aimed(&view, 4, 3, 0), Some((Some(2), 0, 2)));
        // At the very top there is one level.
        assert_eq!(aimed(&view, 4, 0, 200), Some((None, 0, 0)));
        // Below Letters it could go in it, or beside it.
        assert_eq!(aimed(&view, 5, 2, 0), Some((Some(0), 1, 1)));
        assert_eq!(aimed(&view, 5, 2, 32), Some((Some(1), 0, 2)));
    }

    #[test]
    fn dragging_sideways_changes_the_level_in_place() {
        let view = open_tree();

        assert_eq!(aimed(&view, 4, 5, 0), Some((Some(2), 1, 2)));
        assert_eq!(aimed(&view, 4, 5, -16), Some((Some(0), 2, 1)));
        assert_eq!(aimed(&view, 4, 5, -100), Some((None, 1, 0)));
        assert_eq!(aimed(&view, 4, 5, 16), Some((Some(3), 0, 3)));
        assert_eq!(aimed(&view, 5, 6, 0), Some((None, 1, 0)));
    }

    #[test]
    fn an_item_is_never_aimed_into_itself() {
        let view = open_tree();

        for gap in 0..=6 {
            for dx in [-64, -16, 0, 16, 64] {
                let (parent, ..) = aimed(&view, 0, gap, dx).unwrap();

                assert!(matches!(parent, None | Some(5)), "{gap} {dx}: {parent:?}");
            }
        }
    }

    #[test]
    fn a_collapsed_parent_takes_the_item_after_its_children() {
        let mut view = open_tree();

        view.collapse(2);
        // Rows: Documents, Letters, Reports, Pictures.
        assert_eq!(aimed(&view, 5, 3, 32), Some((Some(2), 2, 2)));
    }

    /// A tree without an end: every item holds the next, and item 3 holds item 1 too.
    struct Endless;

    impl TreeSource for Endless {
        /// Returns the next number, and for 3 also item 1 again.
        ///
        /// # Arguments
        ///
        /// * `parent` - The item, or `None` for the top level.
        ///
        /// # Returns
        ///
        /// The children.
        fn children(&self, parent: Option<u64>) -> Vec<u64> {
            match parent {
                None => vec![1],
                Some(3) => vec![1, 4],
                Some(item) => vec![item + 1],
            }
        }

        /// Returns whether an item has children.
        ///
        /// # Arguments
        ///
        /// * `_item` - Not used.
        ///
        /// # Returns
        ///
        /// `true`: every item does.
        fn has_children(&self, _item: u64) -> bool {
            true
        }

        /// Returns the text of an item.
        ///
        /// # Arguments
        ///
        /// * `item` - The item.
        /// * `_column` - Not used.
        ///
        /// # Returns
        ///
        /// Its number.
        fn text(&self, item: u64, _column: usize) -> String {
            item.to_string()
        }
    }

    #[test]
    fn expanding_all_stops_at_the_limit_and_goes_on() {
        let mut view = TreeView::new(Endless);

        assert_eq!(view.expand_all().len(), EXPAND_ALL_LIMIT);
        assert_eq!(view.rows.len(), EXPAND_ALL_LIMIT + 1);
        assert_eq!(view.expand_all().len(), EXPAND_ALL_LIMIT);
        assert_eq!(view.rows.len(), 2 * EXPAND_ALL_LIMIT + 1);
    }

    #[test]
    fn changing_the_source_keeps_what_is_still_there() {
        let mut view = open_tree().selection_mode(SelectionMode::Multiple);

        view.set_selected_items([1, 3, 99]);
        view.source_mut::<VecTree>().unwrap().remove(1);
        assert!(view.source::<Endless>().is_none());
        view.load();

        assert_eq!(view.shown_items(), [0, 2, 3, 4, 5]);
        assert_eq!(view.selected_items(), [3]);
        assert!(view.selection_unreported);
    }

    #[test]
    fn single_mode_keeps_one_item() {
        let mut view = open_tree().selection_mode(SelectionMode::Multiple);

        view.set_selected_items([4, 1]);
        assert_eq!(view.selected_items(), [1, 4]);
        view.set_selection_mode(SelectionMode::Single);
        assert_eq!(view.selected_items(), [1]);
        view.set_selected_items([4, 1]);
        assert_eq!(view.selected_items(), [4]);
        view.set_selected_items([]);
        assert!(view.selected_items().is_empty());
    }
}
