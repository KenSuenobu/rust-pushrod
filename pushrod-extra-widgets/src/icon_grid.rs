// Icon Grid Widget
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

//! # Icon grid
//!
//! Many items shown as icons with captions, in a grid that scrolls: for file managers, image
//! browsers, and launchers.
//!
//! ```text
//!   ┌────────────────────────────────────────┐
//!   │  ┌──┐      ┌──┐      ┌──┐      ┌──┐    │
//!   │  └──┘      └──┘      └──┘      └──┘    │
//!   │ Report    █Notes█   █Budget█   Photo   │   █ █: selected
//!   │  ┌──┐   ┌·······┐   ┌──┐      ┌──┐    │
//!   │  └──┘   : ┌──┐  :   └──┘      └──┘    │   ·: the rubber band
//!   │ Draft   : Plan  :   Ideas      Todo    │
//!   └────────────────────────────────────────┘
//! ```
//!
//! The items come from an [`IconSource`]: a list of pictures and captions.  A `Vec` of
//! [`IconItem`]s is one.  The grid reflows when it is resized, as many columns as fit, and the
//! cells share the width evenly.
//!
//! An [`IconGrid`] is a [`Composite`]: each cell is an [`IconWidget`], and the cells stand in a
//! [`Container`] that scrolls up and down.  Only the cells in view are made, and they are used
//! again as the grid scrolls, so a folder of thousands of files costs no more than one screen.
//!
//! | Input | What happens |
//! |---|---|
//! | Click an icon | selects it alone |
//! | Ctrl-click (Command-click on macOS) | adds the icon to the selection, or takes it out |
//! | Shift-click | selects every icon from the last one clicked to this one |
//! | Drag from empty space | a dotted rubber band selects the icons it touches; with Ctrl or Shift, adds them to the selection |
//! | Click empty space | clears the selection |
//! | Arrow keys, Page Up, Page Down, Home, End | move the selection; Shift extends it |
//! | Ctrl+A | selects every icon |
//! | Typing | jumps to the first icon whose caption starts with what was typed |
//! | Double-click, or Return | activates the icon |
//! | F2 | renames the icon in place: Return or a click elsewhere keeps the new caption, Escape drops it |
//! | Drag an icon | drags the selected icons: drop them between two icons to move them there, or on another widget that accepts an [`IconDrag`] |
//!
//! # Events
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | `SelectionChanged { id }` | the user changes the selection | `Engine::on_selection_change` |
//! | [`IconActivated`] `{ id, index }`, with the standard `Activated { id }` | double-click or Return | [`IconGridCallbacks::on_icon_activate`], or `Engine::on_activate` |
//! | [`Renamed`] `{ id, index, text }` | the user renames an icon and the source takes the caption | [`IconGridCallbacks::on_rename`] |
//!
//! Changes made from code emit nothing.  A drop on another widget reaches the application as the
//! standard `Dropped { id, payload }`, whose payload is an [`IconDrag`].
//!
//! ```mermaid
//! flowchart LR
//!   U[click / band / key / drag] --> G[IconGrid]
//!   G -- pictures and captions in view --> S[IconSource]
//!   G -- rename, move_items --> S
//!   G -- fills --> I[IconWidget cells in the Container]
//!   G -- SelectionChanged / IconActivated / Renamed --> A[application callbacks]
//! ```
//!
//! # Parts
//!
//! The parts are `container` (the [`Container`] the cells scroll in), `editor` (the
//! [`TextField`] shown while a caption is renamed), and `mark` (the line that shows where dragged
//! icons go).  The cells are children of the container's content.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::icon_grid::{IconGrid, IconGridCallbacks, IconItem};
//!
//! let mut engine: Engine<Vec<usize>> = Engine::new(size(400, 200), 30);
//! let items = vec![
//!     IconItem::new("assets/document.png", "Report"),
//!     IconItem::new("assets/document.png", "Notes"),
//! ];
//! let mut grid = IconGrid::new(items).at(10, 10).size(330, 140);
//!
//! grid.set_selection(&[1]);
//! assert_eq!(grid.selection(), [1]);
//!
//! let id = engine.add_widget(grid);
//!
//! engine.on_icon_activate(id, |opened, _ui, _id, index| opened.push(index));
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::rc::Rc;
use std::time::Instant;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::container::Container;
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::list_view::TYPE_AHEAD_TIMEOUT;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::scroll_bar::DEFAULT_THICKNESS;
use pushrod_widgets::text_field::TextField;

/// The size of a cell until [`IconGrid::cell_size`] changes it: room for a picture up to 40
/// pixels high, and a caption under it.
pub const DEFAULT_CELL_SIZE: Size = Size { w: 80, h: 64 };

/// The smallest a cell can be made, across and down, in pixels.
pub const MIN_CELL_SIDE: u32 = 16;

/// The size of a new grid: four cells across and two down, inside a one-pixel frame.
const DEFAULT_SIZE: Size = Size {
    w: 4 * DEFAULT_CELL_SIZE.w + 2 * FRAME,
    h: 2 * DEFAULT_CELL_SIZE.h + 2 * FRAME,
};

/// The width of the frame around the cells.
const FRAME: u32 = 1;

/// The space between a cell's edge and its icon, in pixels.  The rubber band can start there,
/// and the keyboard outline is drawn there.
const CELL_INSET: u32 = 2;

/// The height of the editor shown over a caption being renamed.
const EDITOR_HEIGHT: u32 = 24;

/// How far the editor reaches past each side of its cell, so a longer caption fits.
const EDITOR_OVERHANG: u32 = 10;

/// The width of the line that shows where dragged icons go.
const MARK_WIDTH: u32 = 2;

/// The name of the part the cells scroll in.
const CONTAINER_PART: &str = "container";

/// The name of the text field part shown while a caption is renamed.
const EDITOR_PART: &str = "editor";

/// The name of the line part that shows where dragged icons go.
const MARK_PART: &str = "mark";

/// The properties a form can set, besides the core's.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["cell_width", "cell_height"];

/// The events an icon grid emits, for the widget registry.
pub(crate) const ICON_GRID_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "The selected icons changed.",
        EventKind::SelectionChanged,
        &[],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "Activated",
        "An icon was double-clicked, or Return was pressed.",
        EventKind::Activated,
        &[],
    )
    .with_callback("on_activate"),
    EventInfo::new(
        "IconActivated",
        "An icon was double-clicked, or Return was pressed.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_icon_activate"),
    EventInfo::new(
        "Renamed",
        "The user renamed an icon's caption.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
            PayloadField::new("text", "String"),
        ],
    )
    .with_callback("on_rename"),
];

/// Payload of the custom event posted when the user double-clicks an icon, or presses Return.
/// Receive it with [`IconGridCallbacks::on_icon_activate`], or with
/// `Engine::on_custom::<IconActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct IconActivated {
    /// The icon grid.
    pub id: WidgetId,
    /// The icon activated, as the [`IconSource`] numbers it.
    pub index: usize,
}

/// Payload of the custom event posted after the user renamed an icon in place and the
/// [`IconSource`] took the new caption.  Receive it with [`IconGridCallbacks::on_rename`], or
/// with `Engine::on_custom::<Renamed, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Renamed {
    /// The icon grid.
    pub id: WidgetId,
    /// The icon renamed, as the [`IconSource`] numbers it.
    pub index: usize,
    /// Its new caption.
    pub text: String,
}

/// The data a drag from an icon grid carries.  A drop target accepts it with
/// `DropTarget::new().accepts::<IconDrag>()`, and reads it from the `Dropped` event with
/// `payload.get::<IconDrag>()`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct IconDrag {
    /// The icon grid the icons were dragged from.
    pub id: WidgetId,
    /// The icons dragged, as its [`IconSource`] numbers them, in order.
    pub indices: Vec<usize>,
}

/// Registers icon grid callbacks on an [`Engine`].  For changes of the selection, use
/// `Engine::on_selection_change`.
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait IconGridCallbacks<S> {
    /// Registers a callback that runs each time the user double-clicks an icon, or presses
    /// Return.  `Engine::on_activate` runs then too, but is not told the icon.
    ///
    /// # Arguments
    ///
    /// * `id` - The icon grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and the
    ///   icon's index.
    fn on_icon_activate<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time the user renames an icon in place and the
    /// source takes the new caption.
    ///
    /// # Arguments
    ///
    /// * `id` - The icon grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the icon renamed
    ///   with its new caption.
    fn on_rename<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Renamed) + 'static;
}

impl<S: 'static> IconGridCallbacks<S> for Engine<S> {
    /// See [`IconGridCallbacks::on_icon_activate`].
    ///
    /// # Arguments
    ///
    /// * `id` - The icon grid.
    /// * `callback` - The callback.
    fn on_icon_activate<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<IconActivated, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, id, event.index);
            }
        });
    }

    /// See [`IconGridCallbacks::on_rename`].
    ///
    /// # Arguments
    ///
    /// * `id` - The icon grid.
    /// * `callback` - The callback.
    fn on_rename<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, &Renamed) + 'static,
    {
        self.on_custom::<Renamed, _>(move |state, ui, _source, event| {
            if event.id == id {
                callback(state, ui, event);
            }
        });
    }
}

/// Where an icon grid gets its icons: how many there are, and each one's picture and caption.
///
/// The grid asks for the picture and caption of an icon only while it is in view.  A `Vec` of
/// [`IconItem`]s is a ready-made source that can be renamed and reordered; implement the trait
/// for a folder on disk, or anything else that has many items.
pub trait IconSource: Any {
    /// Returns how many icons there are.
    ///
    /// # Returns
    ///
    /// The number of icons.
    fn len(&self) -> usize;

    /// Returns whether there are no icons.
    ///
    /// # Returns
    ///
    /// `true` when [`IconSource::len`] is 0.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the path of an icon's picture, or the name `pushrod::image_data::register` gave
    /// it.  Called for each icon in view.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon, from 0.
    ///
    /// # Returns
    ///
    /// The picture; one that cannot be loaded is drawn as a crossed box.
    fn image(&self, index: usize) -> String;

    /// Returns an icon's caption.  Called for each icon in view, and while the user types to
    /// find an icon.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon, from 0.
    ///
    /// # Returns
    ///
    /// The caption.
    fn caption(&self, index: usize) -> String;

    /// Gives an icon a new caption.  Called when the user renames it in place.  The default
    /// refuses, which suits a source that cannot be renamed.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    /// * `caption` - The new caption, never empty.
    ///
    /// # Returns
    ///
    /// `true` if the icon took the caption; `false` keeps the old one.
    fn rename(&mut self, index: usize, caption: &str) -> bool {
        let _ = (index, caption);

        false
    }

    /// Moves icons to another place, keeping their order.  Called when the user drops icons
    /// dragged from this grid between two of its icons.  The default refuses, which suits a
    /// source that cannot be reordered.
    ///
    /// # Arguments
    ///
    /// * `indices` - The icons to move, in increasing order.
    /// * `to` - Where they go, as a gap between the icons before the move: 0 is before the
    ///   first, [`IconSource::len`] after the last.  The first icon moved ends up at `to` less
    ///   the number of moved icons before `to`.
    ///
    /// # Returns
    ///
    /// `true` if the icons were moved.
    fn move_items(&mut self, indices: &[usize], to: usize) -> bool {
        let _ = (indices, to);

        false
    }
}

/// One icon of a `Vec<IconItem>` source: a picture and a caption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconItem {
    /// The path of the picture, or the name `pushrod::image_data::register` gave it.
    pub image: String,
    /// The caption under the picture.
    pub caption: String,
}

impl IconItem {
    /// Creates an icon.
    ///
    /// # Arguments
    ///
    /// * `image` - The path of the picture, or the name `pushrod::image_data::register` gave
    ///   it.
    /// * `caption` - The caption under the picture.
    ///
    /// # Returns
    ///
    /// The icon.
    pub fn new(image: impl Into<String>, caption: impl Into<String>) -> Self {
        Self {
            image: image.into(),
            caption: caption.into(),
        }
    }
}

impl IconSource for Vec<IconItem> {
    /// Returns the number of icons.
    ///
    /// # Returns
    ///
    /// The length of the `Vec`.
    fn len(&self) -> usize {
        <[IconItem]>::len(self)
    }

    /// Returns an icon's picture.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    ///
    /// # Returns
    ///
    /// Its picture; empty past the end.
    fn image(&self, index: usize) -> String {
        self.get(index)
            .map(|item| item.image.clone())
            .unwrap_or_default()
    }

    /// Returns an icon's caption.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    ///
    /// # Returns
    ///
    /// Its caption; empty past the end.
    fn caption(&self, index: usize) -> String {
        self.get(index)
            .map(|item| item.caption.clone())
            .unwrap_or_default()
    }

    /// Changes an icon's caption.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    /// * `caption` - The new caption.
    ///
    /// # Returns
    ///
    /// `false` past the end.
    fn rename(&mut self, index: usize, caption: &str) -> bool {
        let Some(item) = self.get_mut(index) else {
            return false;
        };

        item.caption = caption.to_string();
        true
    }

    /// Moves icons to a gap between the others, keeping their order.
    ///
    /// # Arguments
    ///
    /// * `indices` - The icons, in increasing order.
    /// * `to` - The gap, counted before the move.
    ///
    /// # Returns
    ///
    /// `false`, changing nothing, if an index is past the end or the list is not in increasing
    /// order, or `to` is past the end.
    fn move_items(&mut self, indices: &[usize], to: usize) -> bool {
        let len = <[IconItem]>::len(self);
        let increasing = indices.windows(2).all(|pair| pair[0] < pair[1]);

        if indices.is_empty() || !increasing || to > len || indices.iter().any(|&i| i >= len) {
            return false;
        }

        let mut moved = Vec::with_capacity(indices.len());

        for &index in indices.iter().rev() {
            moved.push(self.remove(index));
        }

        moved.reverse();

        let at = landing(indices, to);

        self.splice(at..at, moved);
        true
    }
}

/// Returns where the first of several moved icons lands: the gap less the moved icons before
/// it.
///
/// # Arguments
///
/// * `indices` - The icons moved.
/// * `to` - The gap they go to, counted before the move.
///
/// # Returns
///
/// The index of the first icon moved, after the move.
fn landing(indices: &[usize], to: usize) -> usize {
    to - indices.iter().filter(|&&index| index < to).count()
}

/// How the cells are laid out at the grid's present size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    /// How many cells fit across.
    columns: usize,
    /// The width each cell has, the space between cells shared evenly; at least the cell's.
    stride: u32,
    /// The size of the area the cells are seen through, without the frame and the scroll bar.
    view: Size,
}

/// A rubber band being dragged from empty space.
#[derive(Debug, Clone)]
struct Band {
    /// Where the press was, in the content the cells stand in.
    start: Point,
    /// What was selected before, when Ctrl or Shift was held: the band adds to it.
    base: BTreeSet<usize>,
}

/// How renaming ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// Return: keep the new caption.
    Return,
    /// Escape: keep the old caption.
    Cancel,
    /// The editor lost the keyboard, or its icon left the view: keep the new caption.
    Leave,
}

/// A grid of icons with captions, from an [`IconSource`].
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::icon_grid::{IconGrid, IconItem};
///
/// let items: Vec<IconItem> = ["Report", "Notes", "Budget", "Photo", "Draft"]
///     .into_iter()
///     .map(|caption| IconItem::new("assets/document.png", caption))
///     .collect();
/// let grid = IconGrid::new(items).cell_size(size(80, 64)).size(330, 140);
///
/// // 328 pixels inside the frame: four cells across, two rows.
/// assert_eq!(grid.column_count(), 4);
/// assert_eq!(grid.len(), 5);
/// ```
pub struct IconGrid {
    core: WidgetCore,
    parts: PartList,
    source: Box<dyn IconSource>,
    cell: Size,
    /// The selected icons.
    selected: BTreeSet<usize>,
    /// The icon the keyboard is on.
    cursor: Option<usize>,
    /// The icon a Shift extension starts from.
    anchor: Option<usize>,
    /// The selection the application last heard of, or code set.
    reported: BTreeSet<usize>,
    /// The container's content, which the cells are children of, once the parts are made.
    content_id: Option<WidgetId>,
    /// The cell widgets made so far, in the container's content.
    pool: Vec<WidgetId>,
    /// The icon each cell widget shows, by its place in `pool`; `None` for a hidden one.
    slots: Vec<Option<usize>>,
    /// The layout the cells were last placed with.
    layout: Layout,
    /// How far the cells are scrolled, in pixels.
    offset: Point,
    /// The content size last given to the container.
    content: Size,
    /// Where the grid is in the window, as of the last pointer event.
    origin: Point,
    /// The rubber band being dragged.
    band: Option<Band>,
    /// A press on an icon already selected among others: it is selected alone on release,
    /// unless the press becomes a drag.
    press_single: Option<usize>,
    /// What a drag from the grid would carry, shared with the cells' drag sources.
    drag: Rc<RefCell<Option<IconDrag>>>,
    /// Whether the grid is registered as a drop target.
    drop_registered: bool,
    /// Where an icon dragged from this grid is over the grid, in the window.
    drop_at: Option<Point>,
    /// Where icons dragged from this grid were dropped on it, in the window.
    dropped_at: Option<Point>,
    /// The icon whose caption is being renamed.
    renaming: Option<usize>,
    /// The icon to start renaming the next time the parts are brought up to date.
    rename_request: Option<usize>,
    /// How renaming is to end, the next time the parts are brought up to date.
    finish: Option<Finish>,
    /// What was typed to find an icon, and when the last character came.
    search: String,
    searched_at: Option<Instant>,
    /// Scroll the keyboard's icon into view when the parts are brought up to date.
    reveal: bool,
}

impl fmt::Debug for IconGrid {
    /// Formats the grid's state; the source is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconGrid")
            .field("core", &self.core)
            .field("cell", &self.cell)
            .field("len", &self.source.len())
            .field("selected", &self.selected)
            .field("cursor", &self.cursor)
            .field("renaming", &self.renaming)
            .finish_non_exhaustive()
    }
}

impl IconGrid {
    /// Creates a grid of the icons in a source, with nothing selected.
    ///
    /// It is 322 by 130 pixels at the upper left-hand corner of its parent: four cells of
    /// [`DEFAULT_CELL_SIZE`] across and two down, inside a one-pixel frame.
    ///
    /// # Arguments
    ///
    /// * `source` - The icons, such as a `Vec<IconItem>`.
    ///
    /// # Returns
    ///
    /// The new grid.
    pub fn new(source: impl IconSource) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::FOCUS
                | EventMask::ENGINE,
        );

        let mut grid = Self {
            core,
            parts: PartList::new(),
            source: Box::new(source),
            cell: DEFAULT_CELL_SIZE,
            selected: BTreeSet::new(),
            cursor: None,
            anchor: None,
            reported: BTreeSet::new(),
            content_id: None,
            pool: Vec::new(),
            slots: Vec::new(),
            layout: Layout {
                columns: 1,
                stride: DEFAULT_CELL_SIZE.w,
                view: Size::default(),
            },
            offset: point(0, 0),
            content: Size::default(),
            origin: point(0, 0),
            band: None,
            press_single: None,
            drag: Rc::new(RefCell::new(None)),
            drop_registered: false,
            drop_at: None,
            dropped_at: None,
            renaming: None,
            rename_request: None,
            finish: None,
            search: String::new(),
            searched_at: None,
            reveal: false,
        };

        grid.set_behavior(Behavior::FOCUSABLE);
        grid.layout = grid.compute_layout();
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
    /// The grid, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, the frame and the scroll bar included.  The cells reflow to
    /// as many columns as fit.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self.changed();
        self
    }

    /// Sets the size of each cell: the icon's picture and caption, and the space around them.
    ///
    /// # Arguments
    ///
    /// * `cell` - The size; each side at least [`MIN_CELL_SIDE`].  [`DEFAULT_CELL_SIZE`] by
    ///   default.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn cell_size(mut self, cell: Size) -> Self {
        self.set_cell_size(cell);
        self
    }

    /// Returns the size of each cell.
    ///
    /// # Returns
    ///
    /// The size in pixels.
    pub fn get_cell_size(&self) -> Size {
        self.cell
    }

    /// Sets the size of each cell, and lays the cells out again.
    ///
    /// # Arguments
    ///
    /// * `cell` - The size; a side less than [`MIN_CELL_SIDE`] is raised to it.
    pub fn set_cell_size(&mut self, cell: Size) {
        self.cell = size(cell.w.max(MIN_CELL_SIDE), cell.h.max(MIN_CELL_SIDE));
        self.changed();
    }

    /// Returns how many icons the source has.
    ///
    /// # Returns
    ///
    /// The number of icons.
    pub fn len(&self) -> usize {
        self.source.len()
    }

    /// Returns whether the source has no icons.
    ///
    /// # Returns
    ///
    /// `true` when there is nothing to show.
    pub fn is_empty(&self) -> bool {
        self.source.len() == 0
    }

    /// Returns an icon's caption, as the source gives it.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    ///
    /// # Returns
    ///
    /// The caption, or `None` past the end.
    pub fn caption(&self, index: usize) -> Option<String> {
        (index < self.len()).then(|| self.source.caption(index))
    }

    /// Returns how many cells fit across at the grid's present size.
    ///
    /// # Returns
    ///
    /// The number of columns, at least 1.
    pub fn column_count(&self) -> usize {
        self.compute_layout().columns
    }

    /// Returns the selected icons.
    ///
    /// # Returns
    ///
    /// Their indices, in increasing order.
    pub fn selection(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    /// Selects icons, replacing the selection, and scrolls the first into view.  No event is
    /// emitted.
    ///
    /// # Arguments
    ///
    /// * `indices` - The icons to select; those past the end are left out.  Empty to select
    ///   nothing.
    pub fn set_selection(&mut self, indices: &[usize]) {
        let len = self.len();

        self.selected = indices.iter().copied().filter(|&i| i < len).collect();
        self.reported = self.selected.clone();
        self.cursor = self.selected.first().copied().or(self.cursor);
        self.anchor = self.cursor;
        self.reveal = true;
        self.changed();
    }

    /// Returns the icon the keyboard is on: the one the arrow keys move from, and Return and F2
    /// act on.
    ///
    /// # Returns
    ///
    /// Its index, or `None` before any icon was selected.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// Starts renaming an icon in place: it is scrolled into view, and a text field over its
    /// caption takes the keyboard.  Return or leaving the field keeps the new caption, if the
    /// source takes it; Escape drops it.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon.
    ///
    /// # Returns
    ///
    /// `false`, changing nothing, past the end.
    pub fn start_rename(&mut self, index: usize) -> bool {
        if index >= self.len() {
            return false;
        }

        self.rename_request = Some(index);
        self.cursor = Some(index);
        self.reveal = true;
        self.changed();
        true
    }

    /// Returns the icon whose caption is being renamed.
    ///
    /// # Returns
    ///
    /// Its index, or `None` when nothing is being renamed.
    pub fn renaming(&self) -> Option<usize> {
        self.renaming.or(self.rename_request)
    }

    /// Changes the source's icons, then reads them again.  Selected icons past the new end are
    /// no longer selected.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes the source.
    ///
    /// # Returns
    ///
    /// `false`, without calling `change`, if the source is not a `T`.
    pub fn update_source<T: IconSource>(&mut self, change: impl FnOnce(&mut T)) -> bool {
        {
            let any: &mut dyn Any = &mut *self.source;
            let Some(source) = any.downcast_mut::<T>() else {
                return false;
            };

            change(source);
        }

        self.refresh();
        true
    }

    /// Reads the icons again, after the source changed by another way than
    /// [`IconGrid::update_source`].  Selected icons past the new end are no longer selected.
    pub fn refresh(&mut self) {
        let len = self.len();

        self.selected.retain(|&i| i < len);
        self.reported.retain(|&i| i < len);
        self.cursor = self.cursor.filter(|&i| i < len);
        self.anchor = self.anchor.filter(|&i| i < len);

        // Every cell shows its icon again.
        self.slots.iter_mut().for_each(|slot| *slot = None);
        self.changed();
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Works out how the cells are laid out at the grid's present size.
    fn compute_layout(&self) -> Layout {
        let bounds = self.get_size();
        let inner = size(
            bounds.w.saturating_sub(2 * FRAME),
            bounds.h.saturating_sub(2 * FRAME),
        );
        let rows = |width: u32| {
            let columns = (width / self.cell.w).max(1) as usize;

            (columns, self.len().div_ceil(columns))
        };
        let (_, rows_wide) = rows(inner.w);
        // The scroll bar takes its width from the cells only when they do not fit down.
        let width = if rows_wide as u64 * u64::from(self.cell.h) > u64::from(inner.h) {
            inner.w.saturating_sub(DEFAULT_THICKNESS)
        } else {
            inner.w
        };
        let (columns, _) = rows(width);
        let stride = (width / columns as u32).max(self.cell.w);

        Layout {
            columns,
            stride,
            view: size(width, inner.h),
        }
    }

    /// Returns the rectangle of an icon's cell, in the content the cells stand in.
    fn cell_rect(&self, index: usize) -> Rect {
        let Layout {
            columns, stride, ..
        } = self.layout;
        let (row, column) = (index / columns, index % columns);
        let x = column as u32 * stride + (stride - self.cell.w) / 2;

        Rect::new(
            x as i32,
            (row as u32 * self.cell.h) as i32,
            self.cell.w,
            self.cell.h,
        )
    }

    /// Returns the rectangle of an icon's widget, inside its cell.
    fn icon_rect(&self, index: usize) -> Rect {
        let cell = self.cell_rect(index);

        Rect::new(
            cell.x + CELL_INSET as i32,
            cell.y + CELL_INSET as i32,
            cell.w.saturating_sub(2 * CELL_INSET),
            cell.h.saturating_sub(2 * CELL_INSET),
        )
    }

    /// Turns a content rectangle into one in the grid's own coordinates.
    fn in_grid(&self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + FRAME as i32 - self.offset.x,
            rect.y + FRAME as i32 - self.offset.y,
            rect.w,
            rect.h,
        )
    }

    /// Returns the area the cells are seen through, in the grid's own coordinates.
    fn view_rect(&self) -> Rect {
        Rect::new(
            FRAME as i32,
            FRAME as i32,
            self.layout.view.w,
            self.layout.view.h,
        )
    }

    /// Turns a window position into one in the content the cells stand in.
    fn to_content(&self, at: Point) -> Point {
        point(
            at.x - self.origin.x - FRAME as i32 + self.offset.x,
            at.y - self.origin.y - FRAME as i32 + self.offset.y,
        )
    }

    /// Returns the icons in rows that are at least partly in view.
    fn visible_range(&self) -> std::ops::Range<usize> {
        let (h, columns) = (self.cell.h as i32, self.layout.columns);
        let top = self.offset.y.max(0);
        let bottom = top + self.layout.view.h as i32;
        let first = (top / h) as usize * columns;
        let end = ((bottom + h - 1) / h) as usize * columns;

        first.min(self.len())..end.min(self.len())
    }

    /// Returns the icons whose widget a content rectangle touches.
    fn icons_in(&self, band: Rect) -> BTreeSet<usize> {
        let (h, columns) = (self.cell.h as i32, self.layout.columns);
        let first_row = (band.y.max(0) / h) as usize;
        let last_row = ((band.y + band.h as i32).max(0) / h) as usize;
        let len = self.len();

        (first_row * columns..(last_row + 1) * columns)
            .take_while(|&i| i < len)
            .filter(|&i| self.icon_rect(i).intersection(&band).is_some())
            .collect()
    }

    /// Returns the gap between icons nearest a content position, where dragged icons go: 0
    /// before the first icon, the number of icons after the last.
    fn gap_at(&self, at: Point) -> usize {
        let Layout {
            columns, stride, ..
        } = self.layout;
        let row = (at.y.max(0) / self.cell.h as i32) as usize;
        let x = at.x.max(0) as u32;
        let column = ((x / stride) as usize).min(columns - 1);
        let right_half = x.saturating_sub(column as u32 * stride) >= stride / 2;
        let gap = row * columns + column + usize::from(right_half);

        gap.min(self.len())
    }

    /// Returns the icon a cell widget shows.
    fn icon_of(&self, widget: WidgetId) -> Option<usize> {
        let place = self.pool.iter().position(|&id| id == widget)?;

        self.slots.get(place).copied().flatten()
    }

    /// Selects one icon alone, and puts the keyboard on it.
    fn select_only(&mut self, index: usize) {
        self.selected = BTreeSet::from([index]);
        self.cursor = Some(index);
        self.anchor = Some(index);
    }

    /// Selects the icons from the anchor to one icon, and puts the keyboard on it.
    fn select_range(&mut self, index: usize) {
        let anchor = self.anchor.unwrap_or(index);
        let (from, to) = (anchor.min(index), anchor.max(index));

        self.selected = (from..=to).collect();
        self.cursor = Some(index);
    }

    /// Updates the selection for a press on an icon.
    ///
    /// # Arguments
    ///
    /// * `index` - The icon pressed.
    /// * `count` - 2 or more for a double-click.
    /// * `modifiers` - The keys held.
    /// * `ctx` - Emits the activation.
    fn press_icon(&mut self, index: usize, count: u8, modifiers: Modifiers, ctx: &mut EventCtx) {
        self.press_single = None;

        if count >= 2 {
            self.select_only(index);
            self.activate(index, ctx);
        } else if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
            if !self.selected.remove(&index) {
                self.selected.insert(index);
            }

            self.cursor = Some(index);
            self.anchor = Some(index);
        } else if modifiers.contains(Modifiers::SHIFT) {
            self.select_range(index);
        } else if self.selected.contains(&index) {
            // Dragging keeps the others selected; a click without a drag selects it alone.
            self.press_single = Some(index);
            self.cursor = Some(index);
            self.anchor = Some(index);
        } else {
            self.select_only(index);
        }

        let indices = self.selection();

        *self.drag.borrow_mut() = self.selected.contains(&index).then(|| IconDrag {
            id: self.get_id(),
            indices,
        });
        self.changed();
    }

    /// Emits the activation of an icon.
    fn activate(&self, index: usize, ctx: &mut EventCtx) {
        let id = self.get_id();

        ctx.emit(Event::Activated { id });
        ctx.post(EventTarget::ApplicationOnly, IconActivated { id, index });
    }

    /// Follows the rubber band to a window position: selects what it touches, and shows it.
    fn drag_band(&mut self, at: Point, ctx: &mut EventCtx) {
        let Some(band) = &self.band else {
            return;
        };
        let to = self.to_content(at);
        let rect = Rect::new(
            band.start.x.min(to.x),
            band.start.y.min(to.y),
            band.start.x.abs_diff(to.x) + 1,
            band.start.y.abs_diff(to.y) + 1,
        );
        let mut selected = band.base.clone();

        selected.extend(self.icons_in(rect));

        if selected != self.selected {
            self.selected = selected;
            self.changed();
        }

        // The band is shown cut to the view, in the window.
        let shown = self.in_grid(rect).intersection(&self.view_rect());

        match shown {
            Some(shown) => ctx.show_drag_outline(Rect::new(
                shown.x + self.origin.x,
                shown.y + self.origin.y,
                shown.w,
                shown.h,
            )),
            None => ctx.hide_drag_outline(),
        }
    }

    /// Moves the keyboard to an icon, selecting it alone, or extending the selection to it with
    /// Shift.
    fn move_cursor(&mut self, index: usize, extend: bool) {
        if extend {
            self.select_range(index);
        } else {
            self.select_only(index);
        }

        self.reveal = true;
        self.changed();
    }

    /// Jumps to the first icon whose caption starts with the characters typed in quick
    /// succession.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if an icon matched.
    fn type_to_find(&mut self, c: char) -> Propagation {
        let now = Instant::now();

        if self
            .searched_at
            .is_none_or(|at| now.duration_since(at) > TYPE_AHEAD_TIMEOUT)
        {
            self.search.clear();
        }

        self.searched_at = Some(now);
        self.search.extend(c.to_lowercase());

        let found = (0..self.len()).find(|&i| {
            self.source
                .caption(i)
                .to_lowercase()
                .starts_with(&self.search)
        });
        let Some(index) = found else {
            return Propagation::Continue;
        };

        self.move_cursor(index, false);
        Propagation::Stop
    }

    /// Moves the selection, activates, renames, or finds an icon for a key pressed while the
    /// grid has the keyboard.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let len = self.len();
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let columns = self.layout.columns;
        let page = ((self.layout.view.h / self.cell.h).max(1) as usize) * columns;
        let at = self.cursor;
        let last = len.saturating_sub(1);
        let target = match key {
            Key::Return | Key::KpEnter => {
                if let Some(index) = at {
                    self.activate(index, ctx);
                    return Propagation::Stop;
                }

                return Propagation::Continue;
            }
            Key::F(2) => {
                if let Some(index) = at {
                    self.start_rename(index);
                    return Propagation::Stop;
                }

                return Propagation::Continue;
            }
            Key::Char('a') if command => {
                self.selected = (0..len).collect();
                self.changed();
                return Propagation::Stop;
            }
            Key::Char(c) if !command && !modifiers.contains(Modifiers::ALT) => {
                return self.type_to_find(c);
            }
            Key::Left => at.map_or(0, |i| i.saturating_sub(1)),
            Key::Right => at.map_or(0, |i| (i + 1).min(last)),
            Key::Up => at.map_or(0, |i| i.checked_sub(columns).unwrap_or(i)),
            Key::Down => at.map_or(0, |i| if i + columns < len { i + columns } else { i }),
            Key::PageUp => at.map_or(0, |i| i.saturating_sub(page)),
            Key::PageDown => at.map_or(0, |i| (i + page).min(last)),
            Key::Home => 0,
            Key::End => last,
            _ => return Propagation::Continue,
        };

        if len > 0 {
            self.move_cursor(target, shift);
        }

        Propagation::Stop
    }

    /// Ends renaming: gives the source the new caption unless it was dropped or is unchanged,
    /// hides the editor, and gives the keyboard back to the grid.
    fn end_rename(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, how: Finish) {
        let (Some(index), Some(editor)) = (self.renaming.take(), self.parts.get(EDITOR_PART))
        else {
            return;
        };
        let text = cache
            .get_as::<TextField>(editor)
            .map(TextField::text)
            .unwrap_or_default();
        let text = text.trim();

        if how != Finish::Cancel
            && !text.is_empty()
            && index < self.len()
            && text != self.source.caption(index)
            && self.source.rename(index, text)
        {
            ctx.post(
                EventTarget::ApplicationOnly,
                Renamed {
                    id: self.get_id(),
                    index,
                    text: text.to_string(),
                },
            );

            // The cell shows the new caption.
            self.slots.iter_mut().for_each(|slot| *slot = None);
        }

        // The grid is out of the cache while its parts are brought up to date, so it asks for
        // the keyboard once it is back.
        if cache.focused() == Some(editor) {
            ctx.request_focus(self.get_id());
        }

        if let Some(field) = cache.get_mut(editor)
            && !field.is_hidden()
        {
            field.set_hidden(true);
        }
    }

    /// Shows the editor over the caption of the icon to rename, with its caption selected, and
    /// gives it the keyboard.
    fn begin_rename(&mut self, cache: &mut WidgetCache, index: usize) {
        let Some(editor) = self.parts.get(EDITOR_PART) else {
            return;
        };
        let caption = self.source.caption(index);

        self.renaming = Some(index);

        if let Some(field) = cache.get_as_mut::<TextField>(editor) {
            field.set_text(&caption);
            field.select(0..caption.chars().count());
            field.set_hidden(false);
        }

        cache.set_focus(editor);
    }

    /// Places the editor over the caption of the icon being renamed.
    ///
    /// # Returns
    ///
    /// `false` if the icon is not wholly in view, which ends the renaming.
    fn place_editor(&self, cache: &mut WidgetCache) -> bool {
        let (Some(index), Some(editor)) = (self.renaming, self.parts.get(EDITOR_PART)) else {
            return true;
        };
        let cell = self.in_grid(self.cell_rect(index));
        let view = self.view_rect();

        if cell.intersection(&view) != Some(cell) {
            return false;
        }

        let width = (cell.w + 2 * EDITOR_OVERHANG).min(view.w);
        let right = view.x + view.w as i32 - width as i32;
        let x = (cell.x - EDITOR_OVERHANG as i32).clamp(view.x, right.max(view.x));
        let y = cell.y + cell.h as i32 - EDITOR_HEIGHT as i32;

        if let Some(field) = cache.get_mut(editor) {
            set_rect(field, Rect::new(x, y, width, EDITOR_HEIGHT));
        }

        true
    }

    /// Moves the icons dragged from this grid to the gap they were dropped in.
    fn drop_icons(&mut self, at: Point) {
        let indices = self.selection();

        if indices.is_empty() {
            return;
        }

        let to = self.gap_at(self.to_content(at));

        if !self.source.move_items(&indices, to) {
            return;
        }

        let first = landing(&indices, to);

        self.selected = (first..first + indices.len()).collect();
        self.cursor = Some(first);
        self.anchor = Some(first);
        self.slots.iter_mut().for_each(|slot| *slot = None);
    }

    /// Shows the line where icons dragged from this grid would go, or hides it.
    fn place_mark(&self, cache: &mut WidgetCache) {
        let Some(mark) = self.parts.get(MARK_PART) else {
            return;
        };
        let line = self.drop_at.and_then(|at| {
            let len = self.len();
            let gap = self.gap_at(self.to_content(at));
            let space = (self.layout.stride - self.cell.w) / 2;
            let x = if gap < len {
                self.cell_rect(gap).x - space as i32
            } else {
                let last = self.cell_rect(len.checked_sub(1)?);

                last.x + (last.w + space) as i32
            };
            let row = self.cell_rect(gap.min(len.saturating_sub(1)));
            let rect = Rect::new(
                x - (MARK_WIDTH / 2) as i32,
                row.y + CELL_INSET as i32,
                MARK_WIDTH,
                self.cell.h.saturating_sub(2 * CELL_INSET),
            );

            self.in_grid(rect).intersection(&self.view_rect())
        });

        if let Some(widget) = cache.get_mut(mark) {
            match line {
                Some(rect) => {
                    set_rect(widget, rect);

                    if widget.is_hidden() {
                        widget.set_hidden(false);
                    }
                }
                None if !widget.is_hidden() => widget.set_hidden(true),
                None => {}
            }
        }
    }

    /// Makes a cell widget in the container's content, which a drag can start from.
    fn add_cell(&mut self, cache: &mut WidgetCache, content: WidgetId) {
        let mut icon = IconWidget::new("", "");

        // The grid takes the keyboard, and the clicks.
        icon.set_behavior(Behavior::empty());

        let id = cache.add_child(content, Box::new(icon));
        let shared = Rc::clone(&self.drag);
        let source = DragSource::new(move || match shared.borrow().clone() {
            Some(drag) => DragPayload::new(drag),
            None => DragPayload::new(()),
        })
        .moves(true);

        cache.set_drag_source(id, source);
        self.pool.push(id);
        self.slots.push(None);
    }

    /// Shows the icons in view in the cell widgets, making more when there are not enough, and
    /// hides the rest.
    fn fill_cells(&mut self, cache: &mut WidgetCache, content: WidgetId) {
        let range = self.visible_range();

        while self.pool.len() < range.len() {
            self.add_cell(cache, content);
        }

        for place in 0..self.pool.len() {
            let id = self.pool[place];
            let index = range.clone().nth(place);
            let rect = index.map(|index| self.icon_rect(index));
            let selected = index.is_some_and(|index| self.selected.contains(&index));
            let fresh = self.slots[place] != index;
            let Some(icon) = cache.get_as_mut::<IconWidget>(id) else {
                continue;
            };

            match (index, rect) {
                (Some(index), Some(rect)) => {
                    if fresh {
                        icon.set_path(self.source.image(index));
                        icon.set_caption(self.source.caption(index));
                    }

                    set_rect(icon, rect);

                    if icon.is_selected() != selected {
                        icon.set_selected(selected);
                    }

                    if icon.is_hidden() {
                        icon.set_hidden(false);
                    }
                }
                _ => {
                    if !icon.is_hidden() {
                        icon.set_hidden(true);
                    }
                }
            }

            self.slots[place] = index;
        }
    }

    /// Gives the container the content size the cells need, scrolls the keyboard's icon into
    /// view when asked, and reads back how far the cells are scrolled.
    fn place_content(&mut self, cache: &mut WidgetCache, container: WidgetId) {
        let rows = self.len().div_ceil(self.layout.columns);
        let content = size(
            self.layout.view.w.max(self.cell.w),
            (rows as u32).saturating_mul(self.cell.h),
        );
        let reveal = std::mem::take(&mut self.reveal);
        let cursor = self.cursor.filter(|_| reveal);

        if content == self.content && cursor.is_none() {
            return;
        }

        self.content = content;

        if let Some(view) = cache.get_as_mut::<Container>(container) {
            view.set_content_size(content);

            if let Some(index) = cursor {
                view.ensure_visible(self.cell_rect(index));
            }
        }

        // The container is a part of the grid, so it exists and is a composite.
        let _ = cache.arrange_parts(container);

        if let Some(view) = cache.get_as::<Container>(container) {
            self.offset = view.scroll_offset();
        }

        self.set_invalidated(true);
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

impl Widget for IconGrid {
    /// Returns the grid's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the grid's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lets the grid take presses on its cells, and Return and Escape in the editor, before
    /// they do.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Lists the widget's properties: the core properties, then `cell_width` and
    /// `cell_height`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int("cell_width", i64::from(self.cell.w)));
        list.push(Property::int("cell_height", i64::from(self.cell.h)));
        list
    }

    /// Sets a property by name; `cell_width`, `cell_height`, or else a core property.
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
        let sides = i64::from(MIN_CELL_SIDE)..=i64::from(u16::MAX);

        match (name, value) {
            ("cell_width", PropertyValue::Int(n)) if sides.contains(n) => track(self, |grid| {
                grid.set_cell_size(size(*n as u32, grid.cell.h));
            }),
            ("cell_height", PropertyValue::Int(n)) if sides.contains(n) => track(self, |grid| {
                grid.set_cell_size(size(grid.cell.w, *n as u32));
            }),
            ("cell_width" | "cell_height", PropertyValue::Int(_)) => Err(Error::property(
                name,
                format!("must be at least {MIN_CELL_SIDE}"),
            )),
            _ => set_core_property(self, name, value),
        }
    }

    /// Returns where the focus outline goes: around the cell the keyboard is on, while it is in
    /// view, or inside the frame.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` when the grid is too small for one.
    fn focus_rect(&self) -> Option<Rect> {
        let view = self.view_rect();
        let cell = self
            .cursor
            .filter(|&i| i < self.len())
            .map(|i| self.in_grid(self.cell_rect(i)))
            .filter(|cell| cell.intersection(&view) == Some(*cell));

        cell.or_else(|| paint::framed_focus_rect(self.get_size(), FRAME as u8))
    }

    /// Draws the white area the cells stand in, and its one-pixel frame.  The cells draw the
    /// icons.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the grid.
    fn paint(&self, p: &mut dyn Painter) {
        p.fill_rect(
            Rect::new(0, 0, self.get_size().w, self.get_size().h),
            self.style().background.unwrap_or(Color::WHITE),
        );
        paint::border(p, self.get_size(), Color::BLACK, FRAME as u8);
    }

    /// Describes the grid for assistive technology: a group whose value is the captions of the
    /// selected icons.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let captions: Vec<String> = self
            .selected
            .iter()
            .map(|&i| self.source.caption(i))
            .collect();

        AccessInfo::of(self, Role::Group).with_value(captions.join(", "))
    }

    /// Selects for presses on the cells and on empty space, follows the rubber band, takes the
    /// keys while the grid has the keyboard, ends renaming on Return and Escape in the editor,
    /// and follows drags that started from its cells.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Tells the phase and where the grid is, and emits the grid's events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the grid handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        if let Event::Engine(engine) = event {
            self.follow_engine(engine);
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } if ctx.phase() == EventPhase::Capture => {
                self.origin = ctx.origin();

                let content = self.content_id;

                if let Some(index) = self.icon_of(*id) {
                    self.press_icon(index, *count, ctx.modifiers(), ctx);
                    return Propagation::Stop;
                }

                if Some(*id) == content {
                    let keep = ctx
                        .modifiers()
                        .intersects(Modifiers::CTRL | Modifiers::GUI | Modifiers::SHIFT);
                    let base = if keep {
                        self.selected.clone()
                    } else {
                        BTreeSet::new()
                    };

                    self.press_single = None;
                    *self.drag.borrow_mut() = None;
                    self.band = Some(Band {
                        start: self.to_content(*position),
                        base: base.clone(),
                    });

                    if self.selected != base {
                        self.selected = base;
                        self.changed();
                    }

                    return Propagation::Stop;
                }

                Propagation::Continue
            }
            Event::PointerMoved { position, .. }
                if self.band.is_some() && ctx.phase() == EventPhase::Capture =>
            {
                self.origin = ctx.origin();
                self.drag_band(*position, ctx);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if ctx.phase() == EventPhase::Capture => {
                let band = self.band.take().is_some();

                if band {
                    ctx.hide_drag_outline();
                }

                if let Some(index) = self.press_single.take() {
                    self.select_only(index);
                    self.changed();
                }

                *self.drag.borrow_mut() = None;

                if band {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { id, key, .. }
                if ctx.phase() == EventPhase::Capture
                    && self.parts.get(EDITOR_PART) == Some(*id) =>
            {
                let how = match key {
                    Key::Return | Key::KpEnter => Finish::Return,
                    Key::Escape => Finish::Cancel,
                    _ => return Propagation::Continue,
                };

                self.finish = Some(how);
                self.request_arrange_parts();
                Propagation::Stop
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me && ctx.phase() == EventPhase::Target => self.key(*key, *modifiers, ctx),
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.set_invalidated(true);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the grid as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the grid as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl IconGrid {
    /// Follows what the engine reports: the editor losing the keyboard ends renaming, and a drag
    /// that started from one of the grid's cells is followed: a press that becomes a drag is no
    /// click, the line shows where the icons would go while they are over the grid, and a drop
    /// on the grid moves them.
    fn follow_engine(&mut self, event: &EngineEvent) {
        let me = self.get_id();

        match event {
            EngineEvent::FocusChanged { old, .. }
                if self.renaming.is_some() && *old == self.parts.get(EDITOR_PART) =>
            {
                self.finish.get_or_insert(Finish::Leave);
                self.request_arrange_parts();
            }
            EngineEvent::DragStarted { source } if self.pool.contains(source) => {
                self.press_single = None;
            }
            EngineEvent::DragMoved {
                source,
                position,
                target,
            } if self.pool.contains(source) => {
                let over = (*target == Some(me)).then_some(*position);

                if over != self.drop_at {
                    self.drop_at = over;
                    self.request_arrange_parts();
                }
            }
            EngineEvent::DragEnded {
                source,
                target,
                dropped,
            } if self.pool.contains(source) => {
                if *dropped && *target == Some(me) {
                    self.dropped_at = self.drop_at;
                }

                self.drop_at = None;
                *self.drag.borrow_mut() = None;
                self.request_arrange_parts();
            }
            _ => {}
        }
    }
}

impl Composite for IconGrid {
    /// Creates the container the cells scroll in, the editor, and the drop line.  The cells
    /// are made when the parts are first brought up to date.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let bounds = self.get_size();
        let mut container = Container::new(point(0, 0), bounds, bounds);
        let mut editor = TextField::new();
        let mut mark = Panel::new();

        // The keyboard goes to the grid.
        container.set_behavior(Behavior::empty());
        editor.set_hidden(true);
        mark.set_color(Color::BLACK);
        mark.set_hidden(true);

        parts.add(CONTAINER_PART, container);
        parts.add(EDITOR_PART, editor);
        parts.add(MARK_PART, mark);
    }

    /// Returns the grid's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the grid's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Lays the cells out for the grid's size, moves dropped icons, ends and starts renaming,
    /// shows the icons in view, places the editor and the drop line, and reports a change of the
    /// selection the user made.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the cells.
    /// * `ctx` - Queues the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(container) = self.parts.get(CONTAINER_PART) else {
            return;
        };
        let Some(content) = cache.get_as::<Container>(container).map(Container::content) else {
            return;
        };
        let me = self.get_id();

        self.content_id = Some(content);
        self.origin = cache.absolute_origin(me);

        if !self.drop_registered {
            self.drop_registered =
                cache.set_drop_target(me, DropTarget::new().accepts::<IconDrag>());
        }

        if !self.is_enabled() {
            self.rename_request = None;
            self.finish = Some(Finish::Cancel);
        }

        self.layout = self.compute_layout();

        if let Some(at) = self.dropped_at.take() {
            self.drop_icons(at);
        }

        if let Some(how) = self.finish.take() {
            // The keyboard may have come back to the editor before this sync.
            let back = how == Finish::Leave
                && self
                    .parts
                    .get(EDITOR_PART)
                    .is_some_and(|editor| cache.focused() == Some(editor));

            if !back {
                self.end_rename(cache, ctx, how);
            }
        }

        if self.renaming.is_some_and(|index| index >= self.len()) {
            self.end_rename(cache, ctx, Finish::Cancel);
        }

        let start = self.rename_request.take();

        if start.is_some() {
            self.end_rename(cache, ctx, Finish::Leave);
        }

        self.place_content(cache, container);
        self.fill_cells(cache, content);

        if let Some(index) = start {
            self.begin_rename(cache, index);
        }

        if !self.place_editor(cache) {
            self.end_rename(cache, ctx, Finish::Leave);
        }

        self.place_mark(cache);

        if self.selected != self.reported {
            self.reported = self.selected.clone();
            ctx.emit(Event::SelectionChanged { id: me });
        }
    }

    /// Places the container inside the frame.  The editor and the drop line are placed by
    /// [`Composite::sync_parts`].
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let inner = Rect::new(
            FRAME as i32,
            FRAME as i32,
            bounds.w.saturating_sub(2 * FRAME),
            bounds.h.saturating_sub(2 * FRAME),
        );

        self.parts
            .get(CONTAINER_PART)
            .map(|id| (id, inner))
            .into_iter()
            .collect()
    }

    /// Follows the container as it scrolls, so the right icons are shown.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used: the events are emitted when the parts are brought up to date.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if let Event::ViewportChanged { offset, .. } = event
            && self.parts.get(CONTAINER_PART) == Some(part)
            && *offset != self.offset
        {
            self.offset = *offset;
            self.changed();
        }
    }
}
