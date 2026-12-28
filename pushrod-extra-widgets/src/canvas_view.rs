// Canvas View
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

//! # Canvas view
//!
//! A scrollable, zoomable surface holding positioned items, with selection, a rubber band, and
//! moving: the base of a diagram editor, a node graph, a floor plan, or a form designer.
//!
//! A [`CanvasView`] has a content area of its own size ([`CanvasView::content_size`]) and shows
//! part of it, scaled by a zoom factor.  Each item is a `Widget` placed at a rectangle in
//! **content coordinates**: any widget, or a [`CanvasItem`], a shape drawn by a closure
//! ([`CanvasItem::labeled`] is the gray labelled box of a node graph).  The canvas owns
//! hit-testing, selection, moving, and z-order; what an item means is the application's.  Items
//! are shown, selected, and moved, but not operated: a press on a button item selects it, and
//! no widget of an item is a Tab stop or answers Return or Escape (see [`OPERATED`]).  The one
//! way left to operate an item is a mnemonic in its label (`"_Run"`), which the core activates
//! from anywhere in the window: give item widgets labels without one.
//!
//! - **Scrolling and zooming:** the wheel scrolls (Shift+wheel sideways), Ctrl+wheel zooms
//!   around the pointer, and dragging with the middle button, or with the left button while
//!   Space is held, pans.  Scroll bars are off unless [`CanvasView::scroll_bars`] turns them on.
//! - **Grid** ([`CanvasGrid`]): none, dots, or lines, every `spacing` content pixels; with
//!   [`CanvasView::snap`], moved items snap to it.
//! - **Selection:** a click selects an item (Shift or Ctrl adds or removes it), and dragging on
//!   empty space draws a dotted rubber band that selects what it touches.  Selected items show a
//!   small black handle at each corner.
//! - **Moving:** dragging a selected item moves the whole selection, live or as dotted outlines
//!   (the widget's own or the engine's drawing mode); the arrow keys nudge it by a pixel, or by
//!   a grid step while snapping.  Escape cancels a drag.
//! - **Connectors** ([`Connector`]): straight or right-angled lines between two items, which
//!   follow the items as they move.
//! - **Only what is visible is painted:** an item outside the viewport is hidden, so it is
//!   never painted; the grid and the connectors are drawn for the visible part only.
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | `SelectionChanged { id }` (standard) | the selection changed | the core `Engine::on_selection_change`; read [`CanvasView::selection`] |
//! | [`ItemsMoved`] `{ id, delta }` (custom payload) | a drag or a nudge finished | [`CanvasViewCallbacks::on_items_move`] |
//! | [`ViewChanged`] `{ id, zoom, offset }` (custom payload) | the view zoomed or panned | [`CanvasViewCallbacks::on_view_change`] |
//!
//! It is a composite of two parts: `container`, the core `Container` whose content holds the
//! items, and `overlay`, which draws the handles, the rubber band, and the drag outlines over
//! them.  The canvas itself draws the background, the grid, the connectors, and the border.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Moving: press on an item (SelectionChanged if it was not selected)
//!     Idle --> Banding: press on empty space
//!     Idle --> Panning: middle button, or Space and the left button
//!     Moving --> Idle: release (ItemsMoved if it moved), or Escape
//!     Banding --> Idle: release (SelectionChanged if it changed), or Escape
//!     Panning --> Idle: release (ViewChanged as it pans)
//!     Idle --> Idle: wheel scrolls, Ctrl+wheel zooms (ViewChanged), arrow keys nudge (ItemsMoved)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::{point, rect, size};
//! use pushrod_extra_widgets::canvas_view::{
//!     CanvasGrid, CanvasItem, CanvasView, CanvasViewCallbacks, ConnectorStyle,
//! };
//!
//! let mut engine: Engine<i32> = Engine::new(size(480, 320), 30);
//! let mut canvas = CanvasView::new(size(800, 600))
//!     .grid(CanvasGrid::Dots { spacing: 20 })
//!     .snap(true)
//!     .at(10, 10)
//!     .size(400, 240);
//! let load = canvas.add_item(rect(20, 20, 80, 30), CanvasItem::labeled("Load"));
//! let save = canvas.add_item(rect(160, 60, 80, 30), CanvasItem::labeled("Save"));
//!
//! canvas.add_connector(load, save, ConnectorStyle::RightAngle);
//!
//! let canvas = engine.add_widget(canvas);
//!
//! engine.on_items_move(canvas, |moved, _ui, _id, delta| *moved += delta.x.abs() + delta.y.abs());
//!
//! let view = engine.widgets().get_as::<CanvasView>(canvas).unwrap();
//!
//! assert_eq!(view.item_at(point(30, 30)), Some(load));
//! assert_eq!(view.connectors().len(), 1);
//! ```

use std::fmt;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_widgets::container::{Container, ScrollBars};

/// The size of a canvas until [`CanvasView::size`] sets one.
pub const DEFAULT_SIZE: Size = Size { w: 400, h: 300 };

/// The content size a canvas registered as `extra.canvas_view` has unless its properties say
/// otherwise.
pub const DEFAULT_CONTENT_SIZE: Size = Size { w: 800, h: 600 };

/// The distance between grid dots or lines, in content pixels, unless the grid says otherwise.
pub const DEFAULT_GRID_SPACING: u32 = 20;

/// The smallest zoom factor.
pub const MIN_ZOOM: f32 = 0.1;

/// The largest zoom factor.
pub const MAX_ZOOM: f32 = 8.0;

/// How much one notch of Ctrl+wheel multiplies or divides the zoom factor by.
pub const ZOOM_STEP: f32 = 1.25;

/// How far one notch of the wheel scrolls, in pixels.
pub const WHEEL_STEP: i32 = 60;

/// The side of a selection handle, in pixels.
pub const HANDLE_SIZE: u32 = 5;

/// How far the pointer moves, in pixels, before a press on an item becomes a drag.
pub const DRAG_THRESHOLD: i32 = 3;

/// The width of the canvas's border, in pixels.
pub const BORDER: u32 = 1;

/// The canvas's background.
pub const BACKGROUND: Color = Color::WHITE;

/// The border, the connectors, the handles, the rubber band, and an item's outline and text.
pub const INK: Color = Color::BLACK;

/// The grid's dots.
pub const GRID_DOT: Color = Color::RGB(150, 150, 150);

/// The grid's lines.
pub const GRID_LINE: Color = Color::RGB(225, 225, 225);

/// The fill of a [`CanvasItem::labeled`] box.
pub const ITEM_FILL: Color = Color::RGB(235, 235, 235);

/// The font size of a [`CanvasItem::labeled`] box at a zoom factor of 1.
pub const ITEM_TEXT_SIZE: u16 = 13;

/// The behaviors the canvas takes away from the widgets of its items, since items are selected
/// and moved but never operated: taking the keyboard focus (so none is a Tab stop, or is typed
/// into), and answering Return or Escape as the window's default or cancel button.
pub const OPERATED: Behavior = Behavior::FOCUSABLE
    .union(Behavior::DEFAULT_ACTION)
    .union(Behavior::CANCEL_ACTION);

/// The fill of the overlay: nothing.
const CLEAR: Color = Color::RGBA(0, 0, 0, 0);

/// The smallest distance between grid marks on screen, in pixels; a denser grid is not drawn.
const MIN_GRID_STEP: f32 = 4.0;

/// The events a canvas view emits, for the registry.
pub const CANVAS_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "The selection changed.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "ItemsMoved",
        "A drag or a nudge of the selected items finished.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("delta", "Point"),
        ],
    )
    .with_callback("on_items_move"),
    EventInfo::new(
        "ViewChanged",
        "The view zoomed or panned.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("zoom", "f32"),
            PayloadField::new("offset", "Point"),
        ],
    )
    .with_callback("on_view_change"),
];

/// The grid a canvas draws behind its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CanvasGrid {
    /// No grid.
    #[default]
    None,
    /// A gray dot at every grid point.
    Dots {
        /// The distance between dots, in content pixels.
        spacing: u32,
    },
    /// Light gray lines along every grid row and column.
    Lines {
        /// The distance between lines, in content pixels.
        spacing: u32,
    },
}

impl CanvasGrid {
    /// Reads a grid name, as form files store it.
    ///
    /// # Arguments
    ///
    /// * `name` - `none`, `dots`, or `lines`, in any case.
    /// * `spacing` - The distance between dots or lines, in content pixels.
    ///
    /// # Returns
    ///
    /// The grid, or `None` for any other name.
    pub fn from_name(name: &str, spacing: u32) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "dots" => Some(Self::Dots { spacing }),
            "lines" => Some(Self::Lines { spacing }),
            _ => None,
        }
    }

    /// Returns the distance between the grid's dots or lines.
    ///
    /// # Returns
    ///
    /// The spacing in content pixels, at least 1; `None` when there is no grid.
    pub fn spacing(self) -> Option<u32> {
        match self {
            Self::None => None,
            Self::Dots { spacing } | Self::Lines { spacing } => Some(spacing.max(1)),
        }
    }
}

/// How a connector is drawn between its two items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ConnectorStyle {
    /// One straight line.
    Straight,
    /// Horizontal, vertical, horizontal: out of one item, across halfway, and into the other.
    #[default]
    RightAngle,
}

/// A line between two items.  It leaves the side of `from` that faces `to`, at mid-height, and
/// arrives at the facing side of `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connector {
    /// The item the line starts at.
    pub from: usize,
    /// The item the line ends at.
    pub to: usize,
    /// Straight or right-angled.
    pub style: ConnectorStyle,
}

/// Payload of the custom event posted when a drag or a nudge of the selected items finished.
/// Receive it with [`CanvasViewCallbacks::on_items_move`], or with
/// `Engine::on_custom::<ItemsMoved, _>`.  The items moved are the canvas's selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemsMoved {
    /// The canvas.
    pub id: WidgetId,
    /// How far the items moved, in content pixels.
    pub delta: Point,
}

/// Payload of the custom event posted when the view zoomed or panned.  Receive it with
/// [`CanvasViewCallbacks::on_view_change`], or with `Engine::on_custom::<ViewChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewChanged {
    /// The canvas.
    pub id: WidgetId,
    /// The zoom factor.
    pub zoom: f32,
    /// The point of the zoomed content shown at the viewport's upper left-hand corner, in pixels.
    pub offset: Point,
}

/// The closure that draws a [`CanvasItem`]: the painter, the item's size on screen, and the zoom
/// factor.
type ItemPaint = dyn Fn(&mut dyn Painter, Size, f32);

/// A custom-painted shape for a canvas: a `Widget` drawn by a closure, which is given the zoom
/// factor so text and line widths can follow it.  It is painted into its own texture, only when
/// it is resized or the zoom changes; moving it repaints nothing.
///
/// # Examples
///
/// ```rust
/// use pushrod::color::Color;
/// use pushrod::paint;
/// use pushrod_extra_widgets::canvas_view::CanvasItem;
///
/// // A red square with a black outline.
/// let square = CanvasItem::new(|p, size, _zoom| {
///     paint::fill(p, Color::RED);
///     paint::border(p, size, Color::BLACK, 1);
/// });
///
/// assert_eq!(square.zoom(), 1.0);
/// ```
pub struct CanvasItem {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The canvas's zoom factor.
    zoom: f32,
    /// Draws the item.
    paint: Box<ItemPaint>,
}

impl fmt::Debug for CanvasItem {
    /// Formats the item's shared state and zoom; the closure cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CanvasItem")
            .field("core", &self.core)
            .field("zoom", &self.zoom)
            .finish_non_exhaustive()
    }
}

impl CanvasItem {
    /// Creates an item drawn by a closure.  The canvas places and sizes it.
    ///
    /// # Arguments
    ///
    /// * `paint` - Draws the item: the painter, the item's size on screen (its content size
    ///   times the zoom factor), and the zoom factor.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn new(paint: impl Fn(&mut dyn Painter, Size, f32) + 'static) -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            zoom: 1.0,
            paint: Box::new(paint),
        }
    }

    /// Creates the box of a node graph: a light gray fill, a one-pixel black outline, and a
    /// centered label whose size follows the zoom.
    ///
    /// # Arguments
    ///
    /// * `text` - The label.
    ///
    /// # Returns
    ///
    /// The item.
    pub fn labeled(text: impl Into<String>) -> Self {
        let text = text.into();

        Self::new(move |p, area, zoom| {
            let points = (f32::from(ITEM_TEXT_SIZE) * zoom).round().clamp(1.0, 512.0) as u16;
            let style = TextStyle::new(Font::default().with_size(points), INK, TextJustify::Center);
            let line = p.line_height(&style).min(area.h);
            let inset = area.w.min(4) / 2;

            paint::fill(p, ITEM_FILL);
            paint::border(p, area, INK, 1);
            paint::text(
                p,
                Rect::new(
                    inset as i32,
                    ((area.h - line) / 2) as i32,
                    area.w - 2 * inset,
                    line,
                ),
                &style,
                INK,
                &text,
                Truncate::End,
            );
        })
    }

    /// Returns the zoom factor the item is drawn at.
    ///
    /// # Returns
    ///
    /// The canvas's zoom factor; 1 until the item is on a canvas.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Sets the zoom factor the item is drawn at, and repaints it if it changed.  The canvas
    /// calls this.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor.
    pub fn set_zoom(&mut self, zoom: f32) {
        if self.zoom != zoom {
            self.zoom = zoom;
            self.set_invalidated(true);
        }
    }
}

impl Widget for CanvasItem {
    /// Returns the item's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the item's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Runs the paint closure with the painter, the item's size, and the zoom factor.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the item.
    fn paint(&self, p: &mut dyn Painter) {
        (self.paint)(p, self.get_size(), self.zoom);
    }
}

/// The part drawn over the items: the selection handles, the rubber band, and the dotted
/// outlines of a drag in outline mode.  It is as large as the viewport and transparent, and
/// every press on the canvas lands on it, so items are never operated.
#[derive(Debug)]
struct Overlay {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The selected items, in the overlay's coordinates.
    selected: Vec<Rect>,
    /// The rubber band.
    band: Option<Rect>,
    /// Where the dragged items would go.
    outlines: Vec<Rect>,
}

impl Overlay {
    /// Creates an empty overlay.
    ///
    /// # Returns
    ///
    /// The overlay.
    fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            selected: Vec::new(),
            band: None,
            outlines: Vec::new(),
        }
    }

    /// Replaces what the overlay shows, and repaints it if anything changed.
    ///
    /// # Arguments
    ///
    /// * `selected` - The selected items' rectangles, in the overlay's coordinates.
    /// * `band` - The rubber band.
    /// * `outlines` - Where the dragged items would go.
    fn show(&mut self, selected: Vec<Rect>, band: Option<Rect>, outlines: Vec<Rect>) {
        if self.selected != selected || self.band != band || self.outlines != outlines {
            self.selected = selected;
            self.band = band;
            self.outlines = outlines;
            self.set_invalidated(true);
        }
    }
}

impl Widget for Overlay {
    /// Returns the overlay's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the overlay's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws, on a transparent background, the dotted drag outlines, a black handle at each
    /// corner of every selected item, and the dotted rubber band.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the overlay.
    fn paint(&self, p: &mut dyn Painter) {
        let half = (HANDLE_SIZE / 2) as i32;

        paint::fill(p, CLEAR);

        for outline in &self.outlines {
            dotted_rect(p, *outline);
        }

        for item in &self.selected {
            let (right, bottom) = (item.x + item.w as i32 - 1, item.y + item.h as i32 - 1);

            for (x, y) in [
                (item.x, item.y),
                (right, item.y),
                (item.x, bottom),
                (right, bottom),
            ] {
                p.fill_rect(Rect::new(x - half, y - half, HANDLE_SIZE, HANDLE_SIZE), INK);
            }
        }

        if let Some(band) = self.band {
            dotted_rect(p, band);
        }
    }
}

/// One item of a canvas.
struct Item {
    /// The item's ID: its number in the order items were added, never reused.
    id: usize,
    /// Where it is, in content coordinates.
    bounds: Rect,
    /// Its widget, until the canvas is in a window and adds it to the container.
    pending: Option<Box<dyn Widget>>,
    /// Its widget, once added.
    widget: Option<WidgetId>,
}

impl fmt::Debug for Item {
    /// Formats the item; a widget not yet added is shown only as present or not.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Item")
            .field("id", &self.id)
            .field("bounds", &self.bounds)
            .field("pending", &self.pending.is_some())
            .field("widget", &self.widget)
            .finish()
    }
}

/// What the pointer is doing on the canvas.
#[derive(Debug, Clone, PartialEq)]
enum Gesture {
    /// Nothing.
    Idle,
    /// Panning the view.
    Pan {
        /// The button held.
        button: MouseButton,
        /// The pointer's last window position.
        last: Point,
    },
    /// Drawing a rubber band over empty space.
    Band {
        /// Where the press was, in content coordinates.
        start: Point,
        /// Where the pointer is, in content coordinates.
        end: Point,
        /// The selection the band adds to (empty unless Shift or Ctrl was held).
        base: Vec<usize>,
        /// The selection when the press came, to tell whether it changed.
        before: Vec<usize>,
    },
    /// Pressing, then dragging, the selected items.
    Move {
        /// Where the press was, in viewport coordinates.
        press: Point,
        /// Where the press was, in content coordinates.
        start: Point,
        /// The item pressed.
        primary: usize,
        /// The selected items and where they were when the press came.
        origins: Vec<(usize, Rect)>,
        /// How far the items have moved, in content pixels.
        delta: Point,
        /// `true` once the pointer moved far enough to drag.
        dragging: bool,
        /// `true` to move the items as the pointer moves; `false` to show outlines.
        live: bool,
        /// `true` if a release without a drag leaves only the pressed item selected.
        collapse: bool,
    },
}

/// A scrollable, zoomable surface of items.  See the [module documentation](self).
#[derive(Debug)]
pub struct CanvasView {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The `container` and `overlay` parts.
    parts: PartList,
    /// The size of the content area, in content pixels.
    content: Size,
    /// The zoom factor.
    zoom: f32,
    /// The grid.
    grid: CanvasGrid,
    /// `true` to snap moved items to the grid.
    snap: bool,
    /// When the scroll bars are shown.
    bars: ScrollBars,
    /// The items, bottom-most first.
    items: Vec<Item>,
    /// The ID the next item gets.
    next_id: usize,
    /// The widgets of removed items, to take out of the container.
    removed: Vec<WidgetId>,
    /// `true` when the items' stacking order must be given to the container again.
    restack: bool,
    /// The connectors.
    connectors: Vec<Connector>,
    /// The selected items, in the order selected.
    selection: Vec<usize>,
    /// The zoomed content point shown at the viewport's upper left-hand corner.
    offset: Point,
    /// The offset asked for since the parts were last arranged; the container clamps it.
    wanted: Option<Point>,
    /// The viewport's size: the canvas inside its border, less any scroll bars shown.
    view: Size,
    /// The zoom and offset last reported with [`ViewChanged`].
    reported: Option<(f32, Point)>,
    /// What the pointer is doing.
    gesture: Gesture,
    /// `true` while Space is held, so the left button pans.
    space: bool,
    /// Where the pointer last was over the viewport, in viewport coordinates.
    pointer: Option<Point>,
    /// `true` while a button pressed outside the viewport (on a scroll bar) is held.
    bar_held: bool,
}

impl CanvasView {
    /// Creates an empty canvas, [`DEFAULT_SIZE`] in size: no grid, no snapping, a zoom factor
    /// of 1, and no scroll bars.
    ///
    /// # Arguments
    ///
    /// * `content_size` - The size of the content area the items are placed on.
    ///
    /// # Returns
    ///
    /// The canvas.
    pub fn new(content_size: Size) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::FOCUS
                | EventMask::TIMER,
        );

        let mut canvas = Self {
            core,
            parts: PartList::new(),
            content: content_size,
            zoom: 1.0,
            grid: CanvasGrid::None,
            snap: false,
            bars: ScrollBars::Never,
            items: Vec::new(),
            next_id: 0,
            removed: Vec::new(),
            restack: false,
            connectors: Vec::new(),
            selection: Vec::new(),
            offset: point(0, 0),
            wanted: None,
            view: inner_size(DEFAULT_SIZE),
            reported: None,
            gesture: Gesture::Idle,
            space: false,
            pointer: None,
            bar_held: false,
        };

        canvas.set_behavior(Behavior::FOCUSABLE);
        canvas.set_color(BACKGROUND);
        canvas
    }

    /// Places the canvas.
    ///
    /// # Arguments
    ///
    /// * `x` - Its left edge, relative to its parent.
    /// * `y` - Its top edge, relative to its parent.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sizes the canvas: its viewport and border on screen, not its content.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self.view = inner_size(size(width, height));
        self
    }

    /// Sets the zoom factor the canvas starts at, keeping the content's upper left-hand corner
    /// where it is.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept between [`MIN_ZOOM`] and [`MAX_ZOOM`].
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = clamp_zoom(zoom);
        self.touch();
        self
    }

    /// Sets the grid.
    ///
    /// # Arguments
    ///
    /// * `grid` - None, dots, or lines.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn grid(mut self, grid: CanvasGrid) -> Self {
        self.set_grid(grid);
        self
    }

    /// Sets whether moved items snap to the grid.
    ///
    /// # Arguments
    ///
    /// * `snap` - `true` to snap.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn snap(mut self, snap: bool) -> Self {
        self.set_snap(snap);
        self
    }

    /// Sets when the scroll bars are shown.
    ///
    /// # Arguments
    ///
    /// * `bars` - The policy; a new canvas shows none.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn scroll_bars(mut self, bars: ScrollBars) -> Self {
        self.set_scroll_bars(bars);
        self
    }

    /// Adds an item on top of the others.
    ///
    /// # Arguments
    ///
    /// * `bounds` - Where it goes, in content coordinates.
    /// * `widget` - The item: a [`CanvasItem`], or any other widget.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn item<W: Widget>(mut self, bounds: Rect, widget: W) -> Self {
        self.add_item(bounds, widget);
        self
    }

    /// Adds a connector between two items.
    ///
    /// # Arguments
    ///
    /// * `from` - The item the line starts at.
    /// * `to` - The item the line ends at.
    /// * `style` - Straight or right-angled.
    ///
    /// # Returns
    ///
    /// The canvas, for chaining.
    #[must_use]
    pub fn connector(mut self, from: usize, to: usize, style: ConnectorStyle) -> Self {
        self.add_connector(from, to, style);
        self
    }

    /// Adds an item on top of the others.  The canvas places and sizes the widget, hides it
    /// while it is outside the viewport, and keeps every press on it for itself.
    ///
    /// # Arguments
    ///
    /// * `bounds` - Where it goes, in content coordinates.
    /// * `widget` - The item: a [`CanvasItem`], or any other widget.
    ///
    /// # Returns
    ///
    /// The item's ID: 0 for the first item added, 1 for the next, and so on.  IDs are never
    /// reused.
    pub fn add_item<W: Widget>(&mut self, bounds: Rect, widget: W) -> usize {
        let id = self.next_id;

        self.next_id += 1;
        self.items.push(Item {
            id,
            bounds,
            pending: Some(Box::new(widget)),
            widget: None,
        });
        self.restack = true;
        self.touch();
        id
    }

    /// Removes an item, its widget, and the connectors that end at it.  Removing an item cancels
    /// a drag in progress.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// `true` if there was such an item.
    pub fn remove_item(&mut self, id: usize) -> bool {
        let Some(position) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };

        self.cancel_gesture();

        let item = self.items.remove(position);

        self.removed.extend(item.widget);
        self.selection.retain(|&selected| selected != id);
        self.connectors.retain(|c| c.from != id && c.to != id);
        self.touch();
        true
    }

    /// Returns the items' IDs, bottom-most first.
    ///
    /// # Returns
    ///
    /// The IDs, in stacking order.
    pub fn items(&self) -> Vec<usize> {
        self.items.iter().map(|item| item.id).collect()
    }

    /// Returns the number of items.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns whether the canvas has no items.
    ///
    /// # Returns
    ///
    /// `true` if it has none.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns where an item is.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// Its rectangle in content coordinates, or `None` if there is no such item.
    pub fn item_bounds(&self, id: usize) -> Option<Rect> {
        self.find(id).map(|item| item.bounds)
    }

    /// Moves or resizes an item, without posting an event.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    /// * `bounds` - Its new rectangle, in content coordinates.
    ///
    /// # Returns
    ///
    /// `true` if there was such an item.
    pub fn set_item_bounds(&mut self, id: usize, bounds: Rect) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };

        item.bounds = bounds;
        self.touch();
        true
    }

    /// Returns an item's widget, to read or change it through the window's widgets.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// The widget's ID; `None` if there is no such item, or until the canvas is in a window
    /// and has arranged its parts.
    pub fn item_widget(&self, id: usize) -> Option<WidgetId> {
        self.find(id).and_then(|item| item.widget)
    }

    /// Returns the top-most item at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// The item's ID, or `None` over empty space.
    pub fn item_at(&self, at: Point) -> Option<usize> {
        self.items
            .iter()
            .rev()
            .find(|item| item.bounds.contains(at.x, at.y))
            .map(|item| item.id)
    }

    /// Moves an item above every other item.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// `true` if there was such an item.
    pub fn bring_to_front(&mut self, id: usize) -> bool {
        let Some(position) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        let item = self.items.remove(position);

        self.items.push(item);
        self.restack = true;
        self.touch();
        true
    }

    /// Moves an item below every other item.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// `true` if there was such an item.
    pub fn send_to_back(&mut self, id: usize) -> bool {
        let Some(position) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        let item = self.items.remove(position);

        self.items.insert(0, item);
        self.restack = true;
        self.touch();
        true
    }

    /// Adds a connector between two items.  A connector whose items do not both exist is kept
    /// but not drawn.
    ///
    /// # Arguments
    ///
    /// * `from` - The item the line starts at.
    /// * `to` - The item the line ends at.
    /// * `style` - Straight or right-angled.
    ///
    /// # Returns
    ///
    /// The connector's index in [`CanvasView::connectors`].
    pub fn add_connector(&mut self, from: usize, to: usize, style: ConnectorStyle) -> usize {
        self.connectors.push(Connector { from, to, style });
        self.set_invalidated(true);
        self.connectors.len() - 1
    }

    /// Removes a connector.  The connectors after it move down by one index.
    ///
    /// # Arguments
    ///
    /// * `index` - The connector's index.
    ///
    /// # Returns
    ///
    /// The connector, or `None` if there is no such index.
    pub fn remove_connector(&mut self, index: usize) -> Option<Connector> {
        if index >= self.connectors.len() {
            return None;
        }

        self.set_invalidated(true);
        Some(self.connectors.remove(index))
    }

    /// Returns the connectors, in the order added.
    ///
    /// # Returns
    ///
    /// The connectors.
    pub fn connectors(&self) -> &[Connector] {
        &self.connectors
    }

    /// Returns the points a connector's line passes through.
    ///
    /// # Arguments
    ///
    /// * `index` - The connector's index.
    ///
    /// # Returns
    ///
    /// The points in content coordinates: two for a straight connector, four for a
    /// right-angled one.  `None` if there is no such connector, or one of its items is gone.
    pub fn connector_path(&self, index: usize) -> Option<Vec<Point>> {
        let connector = self.connectors.get(index)?;
        let from = self.item_bounds(connector.from)?;
        let to = self.item_bounds(connector.to)?;
        let middle = |r: Rect| (r.x + r.w as i32 / 2, r.y + r.h as i32 / 2);
        let ((from_x, from_y), (to_x, to_y)) = (middle(from), middle(to));
        let (start, end) = if to_x >= from_x {
            (point(from.x + from.w as i32, from_y), point(to.x, to_y))
        } else {
            (point(from.x, from_y), point(to.x + to.w as i32, to_y))
        };

        Some(match connector.style {
            ConnectorStyle::Straight => vec![start, end],
            ConnectorStyle::RightAngle => {
                let turn = (start.x + end.x) / 2;

                vec![start, point(turn, start.y), point(turn, end.y), end]
            }
        })
    }

    /// Returns the selected items.
    ///
    /// # Returns
    ///
    /// Their IDs, in the order they were selected.
    pub fn selection(&self) -> &[usize] {
        &self.selection
    }

    /// Returns whether an item is selected.
    ///
    /// # Arguments
    ///
    /// * `id` - The item.
    ///
    /// # Returns
    ///
    /// `true` if it is.
    pub fn is_selected(&self, id: usize) -> bool {
        self.selection.contains(&id)
    }

    /// Replaces the selection, without posting an event.  IDs of items that do not exist, and
    /// repeated IDs, are left out.
    ///
    /// A press on an item that has not yet become a drag carries on with the new selection, as
    /// long as the pressed item is still in it: an `on_selection_change` callback can select a
    /// whole group when one member is pressed, and the drag that follows moves the group.  Any
    /// other gesture in progress (a drag under way, a rubber band, a press on an item the new
    /// selection leaves out) is cancelled.
    ///
    /// # Arguments
    ///
    /// * `ids` - The items to select; empty clears the selection.
    pub fn set_selection(&mut self, ids: &[usize]) {
        let mut selection = Vec::new();

        for &id in ids {
            if self.find(id).is_some() && !selection.contains(&id) {
                selection.push(id);
            }
        }

        // A press that is not yet a drag carries on with the new selection.
        let keeps_press = matches!(
            &self.gesture,
            Gesture::Move { primary, dragging: false, .. } if selection.contains(primary)
        );

        if !keeps_press {
            self.cancel_gesture();
        }

        self.selection = selection;

        let bounds = self.selected_bounds();

        if let Gesture::Move { origins, .. } = &mut self.gesture {
            *origins = bounds;
        }

        self.touch();
    }

    /// Returns the size of the content area.
    ///
    /// # Returns
    ///
    /// The size, in content pixels.
    pub fn content_size(&self) -> Size {
        self.content
    }

    /// Sets the size of the content area.  Items outside it stay where they are.
    ///
    /// # Arguments
    ///
    /// * `content_size` - The size, in content pixels.
    pub fn set_content_size(&mut self, content_size: Size) {
        self.content = content_size;
        self.touch();
    }

    /// Returns the zoom factor.
    ///
    /// # Returns
    ///
    /// The factor: 1 shows a content pixel as one pixel.
    pub fn get_zoom(&self) -> f32 {
        self.zoom
    }

    /// Sets the zoom factor, keeping the content point at the middle of the viewport where it
    /// is.  [`ViewChanged`] is posted before the next frame if the view changed.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept between [`MIN_ZOOM`] and [`MAX_ZOOM`].
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom_at(zoom, point(self.view.w as i32 / 2, self.view.h as i32 / 2));
    }

    /// Sets the zoom factor, keeping the content point under a point of the viewport where it
    /// is, as far as the content's edges allow.  [`ViewChanged`] is posted before the next frame
    /// if the view changed.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept between [`MIN_ZOOM`] and [`MAX_ZOOM`].
    /// * `anchor` - The point to zoom around, in viewport coordinates.
    pub fn zoom_at(&mut self, zoom: f32, anchor: Point) {
        let zoom = clamp_zoom(zoom);

        if zoom == self.zoom {
            return;
        }

        let offset = self.wanted.unwrap_or(self.offset);
        let along = |anchor: i32, offset: i32| {
            let content = (anchor + offset) as f32 / self.zoom;

            (content * zoom).round() as i32 - anchor
        };

        self.wanted = Some(point(along(anchor.x, offset.x), along(anchor.y, offset.y)));
        self.zoom = zoom;
        self.touch();
    }

    /// Returns the scroll offset.
    ///
    /// # Returns
    ///
    /// The point of the zoomed content shown at the viewport's upper left-hand corner, in
    /// pixels.
    pub fn offset(&self) -> Point {
        self.offset
    }

    /// Pans so that a point of the zoomed content is at the viewport's upper left-hand corner,
    /// or as near to it as the content allows.  [`ViewChanged`] is posted before the next frame
    /// if the view changed.
    ///
    /// # Arguments
    ///
    /// * `offset` - The point, in pixels of zoomed content.
    pub fn scroll_to(&mut self, offset: Point) {
        self.wanted = Some(offset);
        self.touch();
    }

    /// Returns the viewport's size: the canvas inside its border, less any scroll bars shown.
    ///
    /// # Returns
    ///
    /// The size, in pixels.
    pub fn viewport_size(&self) -> Size {
        self.view
    }

    /// Returns the part of the content that is visible.
    ///
    /// # Returns
    ///
    /// The rectangle, in content coordinates.
    pub fn visible_content(&self) -> Rect {
        let start = self.to_content(point(0, 0));
        let end = self.to_content(point(self.view.w as i32, self.view.h as i32));

        Rect::new(
            start.x,
            start.y,
            (end.x - start.x).max(0) as u32,
            (end.y - start.y).max(0) as u32,
        )
    }

    /// Converts a point of the viewport to content coordinates.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the viewport's upper left-hand corner (inside the border).
    ///
    /// # Returns
    ///
    /// The content point shown there.
    pub fn to_content(&self, at: Point) -> Point {
        let along = |at: i32, offset: i32| ((at + offset) as f32 / self.zoom).floor() as i32;

        point(along(at.x, self.offset.x), along(at.y, self.offset.y))
    }

    /// Converts a content point to viewport coordinates.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// Where it is shown, relative to the viewport's upper left-hand corner; outside the
    /// viewport's size if it is not visible.
    pub fn to_view(&self, at: Point) -> Point {
        point(
            self.scaled(at.x) - self.offset.x,
            self.scaled(at.y) - self.offset.y,
        )
    }

    /// Returns the grid.
    ///
    /// # Returns
    ///
    /// None, dots, or lines.
    pub fn get_grid(&self) -> CanvasGrid {
        self.grid
    }

    /// Sets the grid.
    ///
    /// # Arguments
    ///
    /// * `grid` - None, dots, or lines.
    pub fn set_grid(&mut self, grid: CanvasGrid) {
        self.grid = grid;
        self.set_invalidated(true);
    }

    /// Returns whether moved items snap to the grid.
    ///
    /// # Returns
    ///
    /// `true` if they do.  Without a grid nothing snaps.
    pub fn snaps(&self) -> bool {
        self.snap
    }

    /// Sets whether moved items snap to the grid: a drag puts the pressed item's upper
    /// left-hand corner on a grid point, and the arrow keys move by a grid step.
    ///
    /// # Arguments
    ///
    /// * `snap` - `true` to snap.
    pub fn set_snap(&mut self, snap: bool) {
        self.snap = snap;
    }

    /// Returns when the scroll bars are shown.
    ///
    /// # Returns
    ///
    /// The policy.
    pub fn get_scroll_bars(&self) -> ScrollBars {
        self.bars
    }

    /// Sets when the scroll bars are shown.
    ///
    /// # Arguments
    ///
    /// * `bars` - The policy.
    pub fn set_scroll_bars(&mut self, bars: ScrollBars) {
        self.bars = bars;
        self.touch();
    }

    /// Returns the nearest grid point to a content point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates.
    ///
    /// # Returns
    ///
    /// The grid point; `at` itself when there is no grid.
    pub fn snap_point(&self, at: Point) -> Point {
        match self.grid.spacing() {
            Some(spacing) => point(snap_to(at.x, spacing), snap_to(at.y, spacing)),
            None => at,
        }
    }

    /// Moves the selected items, without posting an event.  The move stops at the edges of the
    /// content, unless the selection already overhangs one: then it is not held back along that
    /// axis.
    ///
    /// # Arguments
    ///
    /// * `delta` - How far to move them, in content pixels.
    ///
    /// # Returns
    ///
    /// How far they moved.
    pub fn move_selection(&mut self, delta: Point) -> Point {
        let origins = self.selected_bounds();
        let delta = self.keep_inside(delta, &origins);

        self.place(&origins, delta);
        delta
    }

    /// Finds an item.
    ///
    /// # Arguments
    ///
    /// * `id` - The item's ID.
    ///
    /// # Returns
    ///
    /// The item, or `None`.
    fn find(&self, id: usize) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Notes a change that the parts must follow: arranges them before the next frame, and
    /// repaints the canvas.
    fn touch(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Scales a content coordinate by the zoom factor.
    ///
    /// # Arguments
    ///
    /// * `value` - The coordinate, in content pixels.
    ///
    /// # Returns
    ///
    /// The coordinate, in pixels of zoomed content.
    fn scaled(&self, value: i32) -> i32 {
        (value as f32 * self.zoom).round() as i32
    }

    /// Scales a content rectangle by the zoom factor.  Its edges are scaled, not its size, so
    /// rectangles that touch still touch.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle, in content coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle in pixels of zoomed content, at least one pixel in each direction.
    fn scaled_rect(&self, rect: Rect) -> Rect {
        let (x, y) = (self.scaled(rect.x), self.scaled(rect.y));
        let right = self.scaled(rect.x + rect.w as i32);
        let bottom = self.scaled(rect.y + rect.h as i32);

        Rect::new(x, y, (right - x).max(1) as u32, (bottom - y).max(1) as u32)
    }

    /// Returns where a content rectangle is shown.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle, in content coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle, in viewport coordinates.
    fn view_rect(&self, rect: Rect) -> Rect {
        let scaled = self.scaled_rect(rect);

        Rect::new(
            scaled.x - self.offset.x,
            scaled.y - self.offset.y,
            scaled.w,
            scaled.h,
        )
    }

    /// Returns the size of the zoomed content.
    ///
    /// # Returns
    ///
    /// The content's size times the zoom factor, in pixels.
    fn scaled_content(&self) -> Size {
        size(
            self.scaled(self.content.w as i32).max(0) as u32,
            self.scaled(self.content.h as i32).max(0) as u32,
        )
    }

    /// Clamps a scroll offset to the zoomed content.
    ///
    /// # Arguments
    ///
    /// * `offset` - The offset wanted.
    ///
    /// # Returns
    ///
    /// The nearest offset that keeps the viewport inside the content.
    fn clamp_offset(&self, offset: Point) -> Point {
        let content = self.scaled_content();
        let max = point(
            content.w.saturating_sub(self.view.w) as i32,
            content.h.saturating_sub(self.view.h) as i32,
        );

        point(offset.x.clamp(0, max.x), offset.y.clamp(0, max.y))
    }

    /// Returns the selected items and where they are.
    ///
    /// # Returns
    ///
    /// Each selected item's ID and rectangle, in content coordinates.
    fn selected_bounds(&self) -> Vec<(usize, Rect)> {
        self.selection
            .iter()
            .filter_map(|&id| self.item_bounds(id).map(|bounds| (id, bounds)))
            .collect()
    }

    /// Shortens a move so the moved items stay inside the content.  A selection that already
    /// overhangs an edge of the content, or is wider than it, is not held back along that axis:
    /// it moves the way it is pushed.
    ///
    /// # Arguments
    ///
    /// * `delta` - The move wanted, in content pixels.
    /// * `origins` - The items and where they started.
    ///
    /// # Returns
    ///
    /// The move allowed.
    fn keep_inside(&self, delta: Point, origins: &[(usize, Rect)]) -> Point {
        let Some(left) = origins.iter().map(|(_, r)| r.x).min() else {
            return point(0, 0);
        };
        let top = origins.iter().map(|(_, r)| r.y).min().unwrap_or(0);
        let right = origins.iter().map(|(_, r)| r.x + r.w as i32).max();
        let bottom = origins.iter().map(|(_, r)| r.y + r.h as i32).max();
        let along = |delta: i32, low: i32, high: i32| {
            // Inside the content, the selection can go back to the near edge (`low`, never
            // above zero) and on to the far one (`high`, never below zero).  Anything else is
            // a selection that already overhangs an edge.
            if low <= 0 && high >= 0 {
                delta.clamp(low, high)
            } else {
                delta
            }
        };

        point(
            along(
                delta.x,
                -left,
                self.content.w as i32 - right.unwrap_or(left),
            ),
            along(delta.y, -top, self.content.h as i32 - bottom.unwrap_or(top)),
        )
    }

    /// Works out how far a drag moves the items: the pointer's travel, snapped so the pressed
    /// item lands on the grid (when snapping), and kept inside the content.
    ///
    /// # Arguments
    ///
    /// * `raw` - The pointer's travel since the press, in content pixels.
    /// * `primary` - The item pressed.
    /// * `origins` - The items and where they started.
    ///
    /// # Returns
    ///
    /// The move, in content pixels.
    fn drag_delta(&self, raw: Point, primary: usize, origins: &[(usize, Rect)]) -> Point {
        let anchor = origins
            .iter()
            .find(|(id, _)| *id == primary)
            .map(|(_, r)| point(r.x, r.y));
        let snapped = match anchor {
            Some(anchor) if self.snap => {
                let landed = self.snap_point(point(anchor.x + raw.x, anchor.y + raw.y));

                point(landed.x - anchor.x, landed.y - anchor.y)
            }
            _ => raw,
        };

        self.keep_inside(snapped, origins)
    }

    /// Puts items at their starting places moved by a distance.
    ///
    /// # Arguments
    ///
    /// * `origins` - The items and where they started.
    /// * `delta` - How far from there to put them, in content pixels.
    fn place(&mut self, origins: &[(usize, Rect)], delta: Point) {
        for (id, origin) in origins {
            if let Some(item) = self.items.iter_mut().find(|item| item.id == *id) {
                item.bounds = Rect::new(origin.x + delta.x, origin.y + delta.y, origin.w, origin.h);
            }
        }

        self.touch();
    }

    /// Ends whatever the pointer is doing without finishing it: dragged items go back to where
    /// they were, and a rubber band's selection is undone.
    fn cancel_gesture(&mut self) {
        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Move { origins, live, .. } => {
                if live {
                    self.place(&origins, point(0, 0));
                }
            }
            Gesture::Band { before, .. } => self.selection = before,
            Gesture::Pan { .. } | Gesture::Idle => {}
        }

        self.touch();
    }

    /// Reports a new selection: emits `SelectionChanged`, and redraws the handles.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits the event.
    fn selection_changed(&mut self, ctx: &mut EventCtx) {
        ctx.emit(Event::SelectionChanged { id: self.get_id() });
        self.touch();
    }

    /// Reports a finished move of the selected items: posts [`ItemsMoved`].
    ///
    /// # Arguments
    ///
    /// * `delta` - How far they moved; nothing is posted for no distance.
    /// * `ctx` - Posts the event.
    fn items_moved(&mut self, delta: Point, ctx: &mut EventCtx) {
        if delta != point(0, 0) {
            ctx.post(
                EventTarget::ApplicationOnly,
                ItemsMoved {
                    id: self.get_id(),
                    delta,
                },
            );
        }
    }

    /// Returns the items a rubber band selects: the ones it adds to, then every item it
    /// touches, bottom-most first.
    ///
    /// # Arguments
    ///
    /// * `start` - One corner of the band, in content coordinates.
    /// * `end` - The opposite corner.
    /// * `base` - The selection the band adds to.
    ///
    /// # Returns
    ///
    /// The selection.
    fn banded(&self, start: Point, end: Point, base: &[usize]) -> Vec<usize> {
        let band = spanning(start, end);
        let mut selection = base.to_vec();

        for item in &self.items {
            if item.bounds.intersection(&band).is_some() && !selection.contains(&item.id) {
                selection.push(item.id);
            }
        }

        selection
    }

    /// Handles a press of the left button on the viewport: starts panning (Space held), moving
    /// (on an item), or a rubber band (on empty space), and selects the item pressed.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in viewport coordinates.
    /// * `window` - Where, in window coordinates.
    /// * `ctx` - Emits `SelectionChanged`, and tells the modifiers held and the drawing mode.
    fn press(&mut self, at: Point, window: Point, ctx: &mut EventCtx) {
        if self.space {
            self.gesture = Gesture::Pan {
                button: MouseButton::Left,
                last: window,
            };
            return;
        }

        let start = self.to_content(at);
        let extend = ctx
            .modifiers()
            .intersects(Modifiers::SHIFT | Modifiers::CTRL | Modifiers::GUI);
        let Some(id) = self.item_at(start) else {
            let before = self.selection.clone();

            // Without Shift or Ctrl, the band starts from nothing: a click on empty space
            // clears the selection.
            if !extend {
                self.selection.clear();
            }

            self.gesture = Gesture::Band {
                start,
                end: start,
                base: self.selection.clone(),
                before,
            };
            self.touch();
            return;
        };
        let was_selected = self.is_selected(id);

        if extend {
            if was_selected {
                self.selection.retain(|&selected| selected != id);
            } else {
                self.selection.push(id);
            }

            self.selection_changed(ctx);

            if was_selected {
                return;
            }
        } else if !was_selected {
            self.selection = vec![id];
            self.selection_changed(ctx);
        }

        self.gesture = Gesture::Move {
            press: at,
            start,
            primary: id,
            origins: self.selected_bounds(),
            delta: point(0, 0),
            dragging: false,
            live: self.effective_drawing_mode(ctx) == DrawingMode::Live,
            collapse: was_selected && !extend && self.selection.len() > 1,
        };
    }

    /// Follows the pointer while a button is held: pans, stretches the rubber band, or drags
    /// the selected items.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the pointer is, in viewport coordinates.
    /// * `window` - Where it is, in window coordinates.
    ///
    /// # Returns
    ///
    /// `true` if a gesture was in progress.
    fn drag(&mut self, at: Point, window: Point) -> bool {
        let content = self.to_content(at);

        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Idle => return false,
            Gesture::Pan { button, last } => {
                let offset = self.wanted.unwrap_or(self.offset);

                self.scroll_to(self.clamp_offset(point(
                    offset.x - (window.x - last.x),
                    offset.y - (window.y - last.y),
                )));
                self.gesture = Gesture::Pan {
                    button,
                    last: window,
                };
            }
            Gesture::Band {
                start,
                base,
                before,
                ..
            } => {
                self.selection = self.banded(start, content, &base);
                self.gesture = Gesture::Band {
                    start,
                    end: content,
                    base,
                    before,
                };
                self.touch();
            }
            Gesture::Move {
                press,
                start,
                primary,
                origins,
                dragging,
                live,
                collapse,
                ..
            } => {
                let far = (at.x - press.x).abs().max((at.y - press.y).abs()) >= DRAG_THRESHOLD;
                let dragging = dragging || far;
                let delta = if dragging {
                    self.drag_delta(
                        point(content.x - start.x, content.y - start.y),
                        primary,
                        &origins,
                    )
                } else {
                    point(0, 0)
                };

                if dragging && live {
                    self.place(&origins, delta);
                }

                self.gesture = Gesture::Move {
                    press,
                    start,
                    primary,
                    origins,
                    delta,
                    dragging,
                    live,
                    collapse,
                };
                self.touch();
            }
        }

        true
    }

    /// Finishes what the pointer was doing when its button is released: reports a move or a
    /// new selection.
    ///
    /// # Arguments
    ///
    /// * `button` - The button released.
    /// * `ctx` - Emits `SelectionChanged` and posts [`ItemsMoved`].
    ///
    /// # Returns
    ///
    /// `true` if the release ended a gesture.
    fn release(&mut self, button: MouseButton, ctx: &mut EventCtx) -> bool {
        let ends = match &self.gesture {
            Gesture::Idle => false,
            Gesture::Pan { button: held, .. } => *held == button,
            Gesture::Band { .. } | Gesture::Move { .. } => button == MouseButton::Left,
        };

        if !ends {
            return false;
        }

        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Band { before, .. } => {
                if self.selection != before {
                    self.selection_changed(ctx);
                }
            }
            Gesture::Move {
                primary,
                origins,
                delta,
                dragging,
                live,
                collapse,
                ..
            } => {
                if dragging {
                    if !live {
                        self.place(&origins, delta);
                    }

                    self.items_moved(delta, ctx);
                } else if collapse {
                    self.selection = vec![primary];
                    self.selection_changed(ctx);
                }
            }
            Gesture::Pan { .. } | Gesture::Idle => {}
        }

        self.touch();
        true
    }

    /// Handles the wheel: zooms around the pointer with Ctrl (or Command) held, scrolls
    /// otherwise (sideways with Shift held).
    ///
    /// # Arguments
    ///
    /// * `precise` - How far the wheel turned, in notches, with fractions.
    /// * `ctx` - Tells the modifiers held.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the view zoomed or scrolled; [`Propagation::Continue`] at the
    /// end of the content, so a container around the canvas can scroll.
    fn wheel(&mut self, precise: (f32, f32), ctx: &EventCtx) -> Propagation {
        let modifiers = ctx.modifiers();

        if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
            let anchor = self
                .pointer
                .unwrap_or(point(self.view.w as i32 / 2, self.view.h as i32 / 2));

            self.zoom_at(self.zoom * ZOOM_STEP.powf(precise.1), anchor);
            return Propagation::Stop;
        }

        let step = WHEEL_STEP as f32;
        let (mut dx, mut dy) = (
            (precise.0 * step).round() as i32,
            (-precise.1 * step).round() as i32,
        );

        if modifiers.contains(Modifiers::SHIFT) {
            (dx, dy) = (dy, dx);
        }

        let offset = self.wanted.unwrap_or(self.offset);
        let target = self.clamp_offset(point(offset.x + dx, offset.y + dy));

        if target == offset {
            return Propagation::Continue;
        }

        self.scroll_to(target);
        Propagation::Stop
    }

    /// Handles a key while the canvas has the focus: the arrow keys nudge the selection, Space
    /// arms panning with the left button, and Escape cancels a drag.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Posts [`ItemsMoved`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a key the canvas used.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        let step = match self.grid.spacing() {
            Some(spacing) if self.snap => spacing as i32,
            _ => 1,
        };
        let delta = match key {
            Key::Left => point(-step, 0),
            Key::Right => point(step, 0),
            Key::Up => point(0, -step),
            Key::Down => point(0, step),
            Key::Char(' ') => {
                self.space = true;
                return Propagation::Stop;
            }
            Key::Escape if self.gesture != Gesture::Idle => {
                self.cancel_gesture();
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };

        if self.selection.is_empty() || self.gesture != Gesture::Idle {
            return Propagation::Continue;
        }

        let moved = self.move_selection(delta);

        self.items_moved(moved, ctx);
        Propagation::Stop
    }

    /// Draws the connectors that cross the viewport.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the canvas and clipped to the viewport.
    fn paint_connectors(&self, p: &mut dyn Painter) {
        let border = BORDER as i32;
        let viewport = Rect::new(0, 0, self.view.w, self.view.h);

        for index in 0..self.connectors.len() {
            let Some(path) = self.connector_path(index) else {
                continue;
            };
            let path: Vec<Point> = path.into_iter().map(|at| self.to_view(at)).collect();
            let (Some(left), Some(top), Some(right), Some(bottom)) = (
                path.iter().map(|at| at.x).min(),
                path.iter().map(|at| at.y).min(),
                path.iter().map(|at| at.x).max(),
                path.iter().map(|at| at.y).max(),
            ) else {
                continue;
            };

            if spanning(point(left, top), point(right, bottom))
                .intersection(&viewport)
                .is_none()
            {
                continue;
            }

            for pair in path.windows(2) {
                p.line(
                    point(pair[0].x + border, pair[0].y + border),
                    point(pair[1].x + border, pair[1].y + border),
                    INK,
                );
            }
        }
    }
}

impl Widget for CanvasView {
    /// Returns the canvas's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the canvas's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Gives the cache the canvas as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Gives the cache the canvas as a composite, for changing.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// The canvas sees the pointer and the wheel before its parts and items do, so that it,
    /// not they, selects, moves, pans, and zooms.
    ///
    /// # Returns
    ///
    /// `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// The canvas does not invert while pressed, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Describes the canvas to a screen reader: a group whose value counts its items and the
    /// selected ones.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(format!(
            "{} items, {} selected",
            self.items.len(),
            self.selection.len()
        ))
    }

    /// Draws the background, the visible part of the grid, the connectors that cross the
    /// viewport, and the one-pixel border.  The items, the handles, and the rubber band are
    /// drawn by the parts, over these.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the canvas.
    fn paint(&self, p: &mut dyn Painter) {
        let border = BORDER as i32;

        paint::fill(p, self.get_color());
        p.clip(Some(Rect::new(border, border, self.view.w, self.view.h)));
        paint_grid(
            p,
            self.grid,
            self.zoom,
            self.offset,
            self.view,
            self.scaled_content(),
        );
        self.paint_connectors(p);
        p.clip(None);
        paint::border(p, self.get_size(), INK, BORDER as u8);
    }

    /// Selects, moves, and rubber-bands items with the left button; pans with the middle
    /// button, or the left button while Space is held; scrolls and zooms with the wheel; and
    /// nudges the selection with the arrow keys.
    ///
    /// Pointer and wheel events are taken on their way down to the parts (the capture phase),
    /// and only over the viewport, so the scroll bars still work.  While a button pressed on a
    /// scroll bar is held, the canvas asks for animation ticks and follows the container on each
    /// one, since a held arrow repeats without any pointer event.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits and posts the canvas's events, and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the canvas handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let border = BORDER as i32;
        let local = |at: Point| point(at.x - origin.x - border, at.y - origin.y - border);
        let viewport = Rect::new(0, 0, self.view.w, self.view.h);
        let inside = |at: Point| viewport.contains(at.x, at.y);
        let descending = ctx.phase() != EventPhase::Bubble;

        match event {
            Event::PointerPressed {
                button, position, ..
            } if descending && inside(local(*position)) => {
                let at = local(*position);

                if self.gesture != Gesture::Idle {
                    return Propagation::Stop;
                }

                match button {
                    MouseButton::Left => self.press(at, *position, ctx),
                    MouseButton::Middle => {
                        self.gesture = Gesture::Pan {
                            button: *button,
                            last: *position,
                        };
                    }
                    _ => return Propagation::Continue,
                }

                ctx.request_focus(self.get_id());
                Propagation::Stop
            }
            Event::PointerPressed { .. } if descending => {
                // A press outside the viewport is on a scroll bar, which pans the container:
                // the canvas follows it when the parts are next arranged.
                self.bar_held = true;
                self.request_arrange_parts();
                ctx.request_animation();
                Propagation::Continue
            }
            Event::Tick { .. } if self.bar_held => {
                // A held scroll bar arrow repeats on ticks, without the pointer moving: the
                // canvas follows the container on each one until the button is released.
                self.request_arrange_parts();
                ctx.request_animation();
                Propagation::Continue
            }
            Event::PointerMoved { position, .. } if descending => {
                let at = local(*position);

                self.pointer = inside(at).then_some(at);

                if self.drag(at, *position) {
                    Propagation::Stop
                } else {
                    if self.bar_held {
                        self.request_arrange_parts();
                    }

                    Propagation::Continue
                }
            }
            Event::PointerReleased { button, .. } if descending => {
                if self.release(*button, ctx) {
                    Propagation::Stop
                } else {
                    if std::mem::take(&mut self.bar_held) {
                        self.request_arrange_parts();
                    }

                    Propagation::Continue
                }
            }
            Event::Scrolled { precise, .. } if descending => {
                self.wheel((precise.x, precise.y), ctx)
            }
            Event::KeyPressed { key, .. } if ctx.phase() == EventPhase::Target => {
                self.key(*key, ctx)
            }
            Event::KeyReleased {
                key: Key::Char(' '),
                ..
            } if ctx.phase() == EventPhase::Target => {
                self.space = false;
                Propagation::Stop
            }
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.space = false;
                self.set_invalidated(true);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

impl Composite for CanvasView {
    /// Creates the container that holds the items, and the overlay drawn over it.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut container =
            Container::new(point(0, 0), self.view, self.scaled_content()).scroll_bars(self.bars);

        // The canvas takes the focus and the keys; its container is never a Tab stop.
        container.set_behavior(Behavior::empty());
        parts.add("container", container);
        parts.add("overlay", Overlay::new());
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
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

    /// Brings the parts up to date: sizes the container's content for the zoom, pans it, adds
    /// the widgets of new items and removes those of removed ones, takes the keyboard away from
    /// every item's widgets (see [`OPERATED`]), places and sizes every item's
    /// widget for the zoom, hides the items outside the viewport, restacks them, gives the
    /// overlay the handles, rubber band, and outlines to draw, and posts [`ViewChanged`] if the
    /// zoom or the offset changed since it was last reported.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`ViewChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let (Some(container_id), Some(overlay_id)) =
            (self.parts.get("container"), self.parts.get("overlay"))
        else {
            return;
        };
        let inner = inner_size(self.get_size());
        let scaled = self.scaled_content();
        let wanted = self.wanted.take();

        // The container first follows a scroll bar the user moved, so the offset read below is
        // the one this frame shows.  (The container exists, so arranging it cannot fail.)
        let _ = cache.arrange_parts(container_id);

        let Some(container) = cache.get_as_mut::<Container>(container_id) else {
            return;
        };

        if container.get_size() != inner {
            container.set_size(inner);
        }

        container.set_scroll_bars(self.bars);
        container.set_content_size(scaled);

        if let Some(offset) = wanted {
            container.scroll_to(offset);
        } else {
            // Clamps the offset to content that shrank.
            container.scroll_by(0, 0);
        }

        let viewport = container.viewport();
        let content = container.content();

        if point(viewport.x, viewport.y) != self.offset || size(viewport.w, viewport.h) != self.view
        {
            self.offset = point(viewport.x, viewport.y);
            self.view = size(viewport.w, viewport.h);
            self.set_invalidated(true);
        }

        for removed in std::mem::take(&mut self.removed) {
            // A widget the application already removed is simply gone.
            let _ = cache.remove(removed);
        }

        if content != container_id {
            let restack = std::mem::take(&mut self.restack);

            for index in 0..self.items.len() {
                if let Some(widget) = self.items[index].pending.take() {
                    self.items[index].widget = Some(cache.add_child(content, widget));
                }

                let Some(widget_id) = self.items[index].widget else {
                    continue;
                };

                // Items are never operated, from the keyboard either.
                disarm(cache, widget_id);

                let placed = self.scaled_rect(self.items[index].bounds);
                let hidden = placed.intersection(&viewport).is_none();

                if let Some(item) = cache.get_as_mut::<CanvasItem>(widget_id) {
                    item.set_zoom(self.zoom);
                }

                if let Some(widget) = cache.get_mut(widget_id) {
                    if widget.get_origin() != point(placed.x, placed.y) {
                        widget.set_origin(point(placed.x, placed.y));
                    }

                    if widget.get_size() != size(placed.w, placed.h) {
                        widget.set_size(size(placed.w, placed.h));
                    }

                    if widget.is_hidden() != hidden {
                        widget.set_hidden(hidden);
                    }
                }

                if restack {
                    // The items are the content's only children, so an item's place among
                    // them is its place in the stacking order.
                    let _ = cache.set_stacking_index(widget_id, index);
                }
            }
        }

        let selected = self
            .selected_bounds()
            .into_iter()
            .map(|(_, bounds)| self.view_rect(bounds))
            .collect();
        let (band, outlines) = match &self.gesture {
            Gesture::Band { start, end, .. } => {
                (Some(self.view_rect(spanning(*start, *end))), Vec::new())
            }
            Gesture::Move {
                origins,
                delta,
                dragging: true,
                live: false,
                ..
            } => (
                None,
                origins
                    .iter()
                    .map(|(_, r)| self.view_rect(Rect::new(r.x + delta.x, r.y + delta.y, r.w, r.h)))
                    .collect(),
            ),
            _ => (None, Vec::new()),
        };

        if let Some(overlay) = cache.get_as_mut::<Overlay>(overlay_id) {
            overlay.show(selected, band, outlines);
        }

        let state = (self.zoom, self.offset);

        if self.reported != Some(state) {
            // The first arrangement is the starting state, not a change.
            if self.reported.is_some() {
                ctx.post(
                    EventTarget::ApplicationOnly,
                    ViewChanged {
                        id: self.get_id(),
                        zoom: self.zoom,
                        offset: self.offset,
                    },
                );
            }

            self.reported = Some(state);
        }
    }

    /// Places the container inside the border, and the overlay over its viewport (not over its
    /// scroll bars).
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let border = BORDER as i32;
        let inner = inner_size(self.get_size());
        let placements = [
            ("container", Rect::new(border, border, inner.w, inner.h)),
            (
                "overlay",
                Rect::new(border, border, self.view.w, self.view.h),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Follows the container when it pans or its viewport changes size by itself (its scroll
    /// bars): arranges the parts again.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ViewportChanged { .. })
            && self.parts.name_of(part) == Some("container")
        {
            self.touch();
        }
    }
}

/// Takes the keyboard away from an item: clears [`OPERATED`] on its widget and on every widget
/// inside it (the parts of a composite, the children of a container), so that none is a Tab
/// stop, takes the focus on a click, or answers Return or Escape.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `item` - The item's widget.
fn disarm(cache: &mut WidgetCache, item: WidgetId) {
    let mut stack = vec![item];

    while let Some(id) = stack.pop() {
        stack.extend_from_slice(cache.children_of(id));

        if let Some(widget) = cache.get_mut(id) {
            let behavior = widget.behavior();

            if behavior.intersects(OPERATED) {
                widget.set_behavior(behavior - OPERATED);
            }
        }
    }
}

/// Returns the size of a canvas inside its border.
///
/// # Arguments
///
/// * `outer` - The canvas's size.
///
/// # Returns
///
/// The size less the border on each side.
pub(crate) fn inner_size(outer: Size) -> Size {
    size(
        outer.w.saturating_sub(2 * BORDER),
        outer.h.saturating_sub(2 * BORDER),
    )
}

/// Keeps a zoom factor between [`MIN_ZOOM`] and [`MAX_ZOOM`].
///
/// # Arguments
///
/// * `zoom` - The factor wanted.
///
/// # Returns
///
/// The factor allowed; 1 for a factor that is not a number.
pub(crate) fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_nan() {
        1.0
    } else {
        zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    }
}

/// Rounds a coordinate to the nearest multiple of a grid spacing.
///
/// # Arguments
///
/// * `value` - The coordinate.
/// * `spacing` - The grid spacing, at least 1.
///
/// # Returns
///
/// The nearest grid coordinate.
pub(crate) fn snap_to(value: i32, spacing: u32) -> i32 {
    let spacing = spacing.max(1) as i32;

    (value as f32 / spacing as f32).round() as i32 * spacing
}

/// Returns the rectangle with two points at opposite corners.
///
/// # Arguments
///
/// * `a` - One corner.
/// * `b` - The opposite corner.
///
/// # Returns
///
/// The rectangle that holds both points, at least one pixel in each direction.
pub(crate) fn spanning(a: Point, b: Point) -> Rect {
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).unsigned_abs() + 1,
        (a.y - b.y).unsigned_abs() + 1,
    )
}

/// Draws a dotted one-pixel rectangle.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - The rectangle.
pub(crate) fn dotted_rect(p: &mut dyn Painter, bounds: Rect) {
    let Rect { x, y, w, h } = bounds;

    if w == 0 || h == 0 {
        return;
    }

    p.dither_overlay(Rect::new(x, y, w, 1), INK);
    p.dither_overlay(Rect::new(x, y + h as i32 - 1, w, 1), INK);
    p.dither_overlay(Rect::new(x, y, 1, h), INK);
    p.dither_overlay(Rect::new(x + w as i32 - 1, y, 1, h), INK);
}

/// Draws a grid over the visible part of some zoomed content.
///
/// # Arguments
///
/// * `p` - The painter, clipped to the viewport, which is [`BORDER`] pixels inside the surface.
/// * `grid` - The grid.
/// * `zoom` - The zoom factor.
/// * `offset` - The point of the zoomed content at the viewport's upper left-hand corner.
/// * `view` - The viewport's size.
/// * `content` - The size of the zoomed content.
pub(crate) fn paint_grid(
    p: &mut dyn Painter,
    grid: CanvasGrid,
    zoom: f32,
    offset: Point,
    view: Size,
    content: Size,
) {
    let Some(spacing) = grid.spacing() else {
        return;
    };
    let step = spacing as f32 * zoom;

    if step < MIN_GRID_STEP {
        return;
    }

    let border = BORDER as i32;
    // The grid marks along one direction that are both visible and inside the content, in
    // surface coordinates.
    let marks = |offset: i32, visible: u32, content: u32| -> Vec<i32> {
        let first = (offset as f32 / step).ceil().max(0.0) as i32;
        let end = (offset + visible as i32).min(content as i32 + 1);

        (first..)
            .map(|n| (n as f32 * step).round() as i32)
            .take_while(|&at| at < end)
            .map(|at| at - offset + border)
            .collect()
    };
    let columns = marks(offset.x, view.w, content.w);
    let rows = marks(offset.y, view.h, content.h);

    match grid {
        CanvasGrid::None => {}
        CanvasGrid::Dots { .. } => {
            for &y in &rows {
                for &x in &columns {
                    p.fill_rect(Rect::new(x, y, 1, 1), GRID_DOT);
                }
            }
        }
        CanvasGrid::Lines { .. } => {
            let wide = (content.w as i32 - offset.x).clamp(0, view.w as i32);
            let tall = (content.h as i32 - offset.y).clamp(0, view.h as i32);

            for &x in &columns {
                p.fill_rect(Rect::new(x, border, 1, tall as u32), GRID_LINE);
            }

            for &y in &rows {
                p.fill_rect(Rect::new(border, y, wide as u32, 1), GRID_LINE);
            }
        }
    }
}

/// Callbacks for canvas view events, registered by canvas ID.
///
/// For the selection, use the core `Engine::on_selection_change(canvas, ..)` and read
/// [`CanvasView::selection`] in it.
pub trait CanvasViewCallbacks<S> {
    /// Registers a callback that runs each time a drag or a nudge of the selected items
    /// finished.
    ///
    /// # Arguments
    ///
    /// * `id` - The canvas.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the canvas's ID, and
    ///   how far the selected items moved, in content pixels.
    fn on_items_move<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Point) + 'static;

    /// Registers a callback that runs each time the view zoomed or panned.
    ///
    /// # Arguments
    ///
    /// * `id` - The canvas.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the canvas's ID, the
    ///   zoom factor, and the scroll offset.
    fn on_view_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f32, Point) + 'static;
}

impl<S: 'static> CanvasViewCallbacks<S> for Engine<S> {
    /// See [`CanvasViewCallbacks::on_items_move`].
    ///
    /// # Arguments
    ///
    /// * `id` - The canvas.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the canvas's ID, and
    ///   how far the selected items moved, in content pixels.
    fn on_items_move<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Point) + 'static,
    {
        self.on_custom::<ItemsMoved, _>(move |state, ui, _source, moved| {
            if moved.id == id {
                callback(state, ui, id, moved.delta);
            }
        });
    }

    /// See [`CanvasViewCallbacks::on_view_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The canvas.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the canvas's ID, the
    ///   zoom factor, and the scroll offset.
    fn on_view_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f32, Point) + 'static,
    {
        self.on_custom::<ViewChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.zoom, changed.offset);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::geometry::rect;

    /// The mockup's graph: Load, Filter, Sort, and Save on a 20-pixel dotted grid.
    fn graph() -> CanvasView {
        let mut canvas = CanvasView::new(size(800, 600))
            .grid(CanvasGrid::Dots { spacing: 20 })
            .size(402, 302);

        for (name, x, y) in [
            ("Load", 20, 20),
            ("Filter", 150, 20),
            ("Sort", 150, 90),
            ("Save", 290, 56),
        ] {
            canvas.add_item(rect(x, y, 84, 34), CanvasItem::labeled(name));
        }

        canvas
    }

    #[test]
    fn items_get_ids_in_order_and_are_found_top_most_first() {
        let mut canvas = graph();
        let over = canvas.add_item(rect(30, 30, 40, 40), CanvasItem::labeled("Note"));

        assert_eq!(canvas.items(), vec![0, 1, 2, 3, 4]);
        assert_eq!(canvas.item_at(point(40, 40)), Some(over));
        assert_eq!(canvas.item_at(point(22, 22)), Some(0));
        assert_eq!(canvas.item_at(point(5, 5)), None);

        assert!(canvas.send_to_back(over));
        assert_eq!(canvas.item_at(point(40, 40)), Some(0));
        assert!(canvas.bring_to_front(over));
        assert_eq!(canvas.items(), vec![0, 1, 2, 3, 4]);
        assert!(!canvas.bring_to_front(99));
    }

    #[test]
    fn removing_an_item_removes_its_connectors_and_selection() {
        let mut canvas = graph();

        canvas.add_connector(0, 1, ConnectorStyle::RightAngle);
        canvas.add_connector(1, 3, ConnectorStyle::Straight);
        canvas.set_selection(&[0, 1]);

        assert!(canvas.remove_item(0));
        assert!(!canvas.remove_item(0));
        assert_eq!(canvas.selection(), &[1]);
        assert_eq!(canvas.connectors().len(), 1);
        assert_eq!(canvas.connectors()[0].from, 1);
        assert_eq!(canvas.len(), 3);

        // IDs are not reused.
        assert_eq!(
            canvas.add_item(rect(0, 0, 10, 10), CanvasItem::labeled("New")),
            4
        );
    }

    #[test]
    fn a_right_angled_connector_turns_halfway() {
        let mut canvas = graph();
        let wire = canvas.add_connector(0, 2, ConnectorStyle::RightAngle);
        let back = canvas.add_connector(3, 1, ConnectorStyle::Straight);

        assert_eq!(
            canvas.connector_path(wire),
            Some(vec![
                point(104, 37),
                point(127, 37),
                point(127, 107),
                point(150, 107)
            ])
        );
        // A connector to an item on the left leaves by the left side.
        assert_eq!(
            canvas.connector_path(back),
            Some(vec![point(290, 73), point(234, 37)])
        );
        assert_eq!(canvas.connector_path(9), None);
        assert_eq!(canvas.remove_connector(back).map(|c| c.to), Some(1));
        assert_eq!(canvas.remove_connector(back), None);
    }

    #[test]
    fn selection_keeps_only_existing_items_once() {
        let mut canvas = graph();

        canvas.set_selection(&[2, 9, 2, 0]);

        assert_eq!(canvas.selection(), &[2, 0]);
        assert!(canvas.is_selected(0));
        assert!(!canvas.is_selected(1));
    }

    #[test]
    fn a_drag_snaps_the_pressed_item_to_the_grid() {
        let mut canvas = graph().snap(true);
        let origins = vec![(1, rect(150, 20, 84, 34)), (2, rect(150, 90, 84, 34))];

        // Filter starts at x 150, which is off the grid; 13 to the right lands it on 160.
        assert_eq!(canvas.drag_delta(point(13, 4), 1, &origins), point(10, 0));
        assert_eq!(canvas.snap_point(point(31, 49)), point(40, 40));

        canvas.set_snap(false);
        assert_eq!(canvas.drag_delta(point(13, 4), 1, &origins), point(13, 4));
    }

    #[test]
    fn a_move_stops_at_the_edges_of_the_content() {
        let mut canvas = graph();

        canvas.set_selection(&[0, 3]);

        assert_eq!(canvas.move_selection(point(-500, -500)), point(-20, -20));
        assert_eq!(canvas.item_bounds(0), Some(rect(0, 0, 84, 34)));
        assert_eq!(canvas.item_bounds(3), Some(rect(270, 36, 84, 34)));
        assert_eq!(canvas.move_selection(point(5000, 0)), point(446, 0));
        assert_eq!(canvas.item_bounds(3), Some(rect(716, 36, 84, 34)));
    }

    #[test]
    fn a_selection_that_overhangs_an_edge_is_not_held_back_on_that_axis() {
        let mut canvas = graph();
        let right = canvas.add_item(rect(900, 20, 84, 34), CanvasItem::labeled("Right"));
        let left = canvas.add_item(rect(-50, 700, 84, 34), CanvasItem::labeled("Left"));

        // Past the right edge: free sideways, either way; still held at the top.
        canvas.set_selection(&[right]);

        assert_eq!(canvas.move_selection(point(1, 0)), point(1, 0));
        assert_eq!(canvas.item_bounds(right), Some(rect(901, 20, 84, 34)));
        assert_eq!(canvas.move_selection(point(-1, -500)), point(-1, -20));
        assert_eq!(canvas.item_bounds(right), Some(rect(900, 0, 84, 34)));

        // Past the left and bottom edges: free both ways.
        canvas.set_selection(&[left]);

        assert_eq!(canvas.move_selection(point(-1, 1)), point(-1, 1));
        assert_eq!(canvas.item_bounds(left), Some(rect(-51, 701, 84, 34)));

        // Back inside, it is held at the edges again.
        assert_eq!(canvas.move_selection(point(100, -200)), point(100, -200));
        assert_eq!(canvas.move_selection(point(-500, 0)), point(-49, 0));

        // Content that shrank leaves Save outside it.
        canvas.set_content_size(size(280, 600));
        canvas.set_selection(&[3]);

        assert_eq!(canvas.move_selection(point(-1, 0)), point(-1, 0));
        assert_eq!(canvas.item_bounds(3), Some(rect(289, 56, 84, 34)));
    }

    #[test]
    fn a_rubber_band_selects_what_it_touches_and_adds_to_its_base() {
        let canvas = graph();

        assert_eq!(
            canvas.banded(point(140, 10), point(240, 130), &[]),
            vec![1, 2]
        );
        assert_eq!(
            canvas.banded(point(240, 130), point(140, 80), &[0]),
            vec![0, 2]
        );
        assert!(canvas.banded(point(0, 0), point(10, 10), &[]).is_empty());
    }

    #[test]
    fn zooming_around_a_point_keeps_the_content_under_it() {
        let mut canvas = graph();

        assert_eq!(canvas.viewport_size(), size(400, 300));

        canvas.zoom_at(2.0, point(100, 50));

        assert_eq!(canvas.get_zoom(), 2.0);
        // The container clamps and applies it; until then it is the offset wanted.
        assert_eq!(canvas.wanted, Some(point(100, 50)));

        canvas.offset = point(100, 50);
        assert_eq!(canvas.to_content(point(100, 50)), point(100, 50));
        assert_eq!(canvas.to_view(point(100, 50)), point(100, 50));
        assert_eq!(canvas.visible_content(), rect(50, 25, 200, 150));
    }

    #[test]
    fn zoom_is_kept_in_range() {
        let mut canvas = graph();

        canvas.set_zoom(100.0);
        assert_eq!(canvas.get_zoom(), MAX_ZOOM);
        canvas.set_zoom(0.0);
        assert_eq!(canvas.get_zoom(), MIN_ZOOM);
        assert_eq!(clamp_zoom(f32::NAN), 1.0);
    }

    #[test]
    fn rectangles_scale_by_their_edges() {
        let canvas = graph().zoom(1.6);

        assert_eq!(
            canvas.scaled_rect(rect(20, 20, 84, 34)),
            rect(32, 32, 134, 54)
        );
        assert_eq!(canvas.scaled_content(), size(1280, 960));
        assert_eq!(canvas.clamp_offset(point(5000, -3)), point(880, 0));
    }

    #[test]
    fn grid_names_are_read_in_any_case() {
        assert_eq!(
            CanvasGrid::from_name("DOTS", 10),
            Some(CanvasGrid::Dots { spacing: 10 })
        );
        assert_eq!(
            CanvasGrid::from_name("lines", 8),
            Some(CanvasGrid::Lines { spacing: 8 })
        );
        assert_eq!(CanvasGrid::from_name("none", 8), Some(CanvasGrid::None));
        assert_eq!(CanvasGrid::from_name("squares", 8), None);
        assert_eq!(CanvasGrid::Lines { spacing: 0 }.spacing(), Some(1));
        assert_eq!(CanvasGrid::None.spacing(), None);
    }

    #[test]
    fn cancelling_a_live_drag_puts_the_items_back() {
        let mut canvas = graph();
        let origins = vec![(0, rect(20, 20, 84, 34))];

        canvas.set_selection(&[0]);
        canvas.place(&origins, point(40, 40));
        canvas.gesture = Gesture::Move {
            press: point(30, 30),
            start: point(30, 30),
            primary: 0,
            origins,
            delta: point(40, 40),
            dragging: true,
            live: true,
            collapse: false,
        };
        canvas.cancel_gesture();

        assert_eq!(canvas.item_bounds(0), Some(rect(20, 20, 84, 34)));
        assert_eq!(canvas.gesture, Gesture::Idle);
    }
}
