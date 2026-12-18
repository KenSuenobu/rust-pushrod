// Design mode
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

//! Design mode: the hooks a form designer (such as Chassis) uses to select, move, resize, and
//! edit `Widget`s without the `Widget`s reacting.
//!
//! Design mode covers one `Widget` and its descendants: the form being designed.  Everything
//! else in the window (the designer's own palette, inspector, and menus) keeps working.  Turn it
//! on with [`Engine::set_design_mode`](crate::engine::Engine::set_design_mode) and a
//! [`DesignMode`], and off again with `None`:
//!
//! ```text
//!   input ──> design filter ──> event filters ──> capture ──> target ──> bubble
//!                  │
//!                  └── the target is in the designed form: the event selects, moves,
//!                      or resizes a Widget, and no Widget receives it
//! ```
//!
//! # What design mode does
//!
//! - **No `Widget` reacts.**  An event filter (see the [`filter`](crate::filter) module)
//!   swallows every input event meant for the designed form; each is reported with
//!   [`EngineEvent::EventFiltered`](crate::event::EngineEvent::EventFiltered) and the filter ID
//!   [`DESIGN_FILTER`].  The form's `Widget`s are also inert
//!   ([`WidgetCache::is_inert`](crate::cache::WidgetCache::is_inert)): they take no keyboard
//!   focus, show no hovered or pressed look, answer no mnemonic, and show the arrow pointer.
//! - **Hit testing finds every object.**
//!   [`WidgetCache::design_hit`](crate::cache::WidgetCache::design_hit) returns the `Widget` at
//!   a point, disabled ones included.  The parts of a composite are not separately selectable:
//!   a hit on a part selects the composite.
//! - **The pointer edits.**  A press selects (Shift adds to or removes from the selection),
//!   a drag moves the selection, and a drag on one of the eight [`Handle`]s resizes.  Dropping a
//!   `Widget` over another container moves it into that container; inside a container with a
//!   layout, a drag reorders the children instead.  While dragging, a dotted outline follows the
//!   pointer and the change is made on release, so no `Widget` is repainted during the drag.
//!   With [`DesignMode::follow_drawing_mode`], the dragged `Widget`s follow the pointer
//!   themselves while the [drawing mode](crate::drawing_mode) is live; the change is still made,
//!   and recorded, once, on release.
//! - **A double-click activates.**  A double-click that does not become a drag queues
//!   [`EngineEvent::DesignActivated`](crate::event::EngineEvent::DesignActivated), so a designer
//!   can open the `Widget`'s code.
//! - **A move snaps.**  A moved `Widget` snaps to its siblings' and its container's edges and
//!   centers within the [snap distance](DesignMode::with_snap_distance), shown with dotted
//!   alignment guides, and otherwise to the container's grid
//!   ([`DesignMode::with_grid`]).  Holding Alt while dragging turns snapping off.
//! - **A drag on empty space selects a rectangle.**  Dragging from the form's own background
//!   draws a dotted selection rectangle (a marquee); every `Widget` that lies wholly inside it
//!   is selected, its outermost such `Widget`s only.  Shift keeps the selection there was and
//!   adds to it.
//! - **An overlay shows the selection.**  The selection outline, the handles, the drag outline,
//!   and the alignment guides are drawn over the composed frame, right after the form's
//!   `Widget`s; no `Widget` texture is repainted for them.  What is drawn after the form (a
//!   menu, a pop-up, a dialog, a `Widget` that follows it) covers the overlay and takes the
//!   presses there.
//! - **Edits are undoable.**  Every change is a [`DesignEdit`], which is a
//!   [`Command`]: the pointer's edits are recorded on the engine's
//!   [`UndoStack`](crate::undo::UndoStack), and the designer pushes its own (a property typed
//!   into an inspector, a layout chosen from a menu) with
//!   [`Ui::push_command`](crate::engine::Ui::push_command).  Each applied edit queues
//!   [`EngineEvent::DesignChanged`](crate::event::EngineEvent::DesignChanged).
//!
//! Turning design mode off restores everything: the `Widget`s were never disabled or changed,
//! only shielded from input.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::design::{DesignEdit, DesignMode};
//! use pushrod::engine::Engine;
//! use pushrod::geometry::{point, size};
//! use pushrod::root_widget::RootWidget;
//!
//! let mut engine: Engine<()> = Engine::new(size(320, 200), 30);
//! let form = engine.add_widget(RootWidget::new(size(200, 150)));
//! let label = engine.add_child_widget(form, RootWidget::new(size(60, 20)));
//!
//! engine.set_design_mode(Some(DesignMode::new(form))).unwrap();
//!
//! // Move the label as an inspector would, as one undo step.
//! let edit = DesignEdit::move_to(engine.widgets(), label, point(40, 30)).unwrap();
//!
//! engine.push_command(edit, &mut ());
//! assert_eq!(engine.widgets().get(label).unwrap().get_origin(), point(40, 30));
//!
//! engine.undo(&mut ());
//! assert_eq!(engine.widgets().get(label).unwrap().get_origin(), point(0, 0));
//!
//! // Back to run mode.
//! engine.set_design_mode(None).unwrap();
//! ```

use crate::cache::WidgetCache;
use crate::engine::Ui;
use crate::error::{Error, Result};
use crate::filter::FilterId;
use crate::form::LayoutSpec;
use crate::geometry::{Point, Rect, Size};
use crate::layout::LayoutParams;
use crate::pointer::PointerShape;
use crate::registry::PropertyValue;
use crate::undo::Command;
use crate::widget::WidgetId;

/// The filter ID that [`EngineEvent::EventFiltered`](crate::event::EngineEvent::EventFiltered)
/// carries when design mode swallowed the event.  No filter installed with
/// [`Engine::add_event_filter`](crate::engine::Engine::add_event_filter) ever gets this ID.
pub const DESIGN_FILTER: FilterId = FilterId(u64::MAX);

/// The width and height of a selection handle, in pixels.
pub const HANDLE_SIZE: u32 = 6;

/// How far outside a selected `Widget` its selection outline is drawn, in pixels.
pub const SELECTION_MARGIN: u32 = 3;

/// The thickness of the selection outline, in pixels.
pub const SELECTION_WIDTH: u32 = 2;

/// How close an edge or center must come to another `Widget`'s before a moved `Widget` snaps to
/// it, unless [`DesignMode::with_snap_distance`] says otherwise.
pub const DEFAULT_SNAP_DISTANCE: u32 = 4;

/// The smallest width or height a handle resizes a `Widget` to, in pixels.
pub const MIN_DESIGN_SIZE: u32 = 4;

/// How far the pointer must travel from a press before the press becomes a drag, in pixels.
pub const DRAG_THRESHOLD: u32 = 3;

/// The design mode settings: which form is being designed, how moved `Widget`s snap, and
/// whether the pointer may move and resize them.
///
/// Create one with [`DesignMode::new`] and hand it to
/// [`Engine::set_design_mode`](crate::engine::Engine::set_design_mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesignMode {
    root: WidgetId,
    snap_distance: u32,
    grid: u32,
    editable: bool,
    live: bool,
}

impl DesignMode {
    /// Creates the settings for designing one form.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root `Widget`; it and its descendants are designed.
    ///
    /// # Returns
    ///
    /// The settings, with [`DEFAULT_SNAP_DISTANCE`], no grid, and dragging allowed.
    pub fn new(root: WidgetId) -> Self {
        Self {
            root,
            snap_distance: DEFAULT_SNAP_DISTANCE,
            grid: 0,
            editable: true,
            live: false,
        }
    }

    /// Makes design mode select without editing: a press still selects a `Widget` (Shift adds
    /// or removes it), but neither dragging a `Widget` nor dragging a handle moves or resizes
    /// anything, so no design edit is made or recorded.  For a designer that cannot yet save
    /// what the pointer does.
    ///
    /// # Returns
    ///
    /// The settings.
    ///
    /// # Examples
    ///
    /// ```
    /// use pushrod::design::DesignMode;
    ///
    /// let mode = DesignMode::new(1).selection_only();
    ///
    /// assert!(!mode.is_editable());
    /// assert!(DesignMode::new(1).is_editable());
    /// ```
    pub fn selection_only(mut self) -> Self {
        self.editable = false;
        self
    }

    /// Returns whether the pointer may move and resize the designed `Widget`s.
    ///
    /// # Returns
    ///
    /// `true` unless [`selection_only`](Self::selection_only) was called.
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// Makes moving and resizing follow the [drawing mode](crate::drawing_mode): while it is
    /// [`DrawingMode::Live`](crate::drawing_mode::DrawingMode::Live), the dragged `Widget`s move
    /// and resize with the pointer; while it is
    /// [`DrawingMode::Outline`](crate::drawing_mode::DrawingMode::Outline), only a dotted outline
    /// follows the pointer.  Either way the edit is made, and recorded, once, on release.
    /// `Widget`s that a layout places are always shown with the outline.  Without this setting
    /// the outline is always used.
    ///
    /// # Returns
    ///
    /// The settings.
    ///
    /// # Examples
    ///
    /// ```
    /// use pushrod::design::DesignMode;
    ///
    /// assert!(DesignMode::new(1).follow_drawing_mode().follows_drawing_mode());
    /// assert!(!DesignMode::new(1).follows_drawing_mode());
    /// ```
    pub fn follow_drawing_mode(mut self) -> Self {
        self.live = true;
        self
    }

    /// Returns whether moving and resizing follow the drawing mode.
    ///
    /// # Returns
    ///
    /// `true` if [`follow_drawing_mode`](Self::follow_drawing_mode) was called.
    pub fn follows_drawing_mode(&self) -> bool {
        self.live
    }

    /// Sets how close a moved `Widget` must come to a sibling's edge or center, or to its
    /// container's, before it snaps to it and an alignment guide is shown.
    ///
    /// # Arguments
    ///
    /// * `distance` - The distance in pixels; `0` turns snapping and the guides off.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn with_snap_distance(mut self, distance: u32) -> Self {
        self.snap_distance = distance;
        self
    }

    /// Sets the grid a moved `Widget` snaps to.  Along each axis where no sibling's or
    /// container's edge or center is within the [snap distance](Self::with_snap_distance), the
    /// moved `Widget`'s upper left-hand corner snaps to the nearest grid line of its container.
    /// Holding Alt while dragging turns all snapping off.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The grid's spacing in pixels; `0` or `1` turns grid snapping off.
    ///
    /// # Returns
    ///
    /// The settings.
    ///
    /// # Examples
    ///
    /// ```
    /// use pushrod::design::DesignMode;
    ///
    /// assert_eq!(DesignMode::new(1).with_grid(8).grid(), 8);
    /// assert_eq!(DesignMode::new(1).grid(), 0);
    /// ```
    pub fn with_grid(mut self, spacing: u32) -> Self {
        self.grid = spacing;
        self
    }

    /// Returns the grid a moved `Widget` snaps to.
    ///
    /// # Returns
    ///
    /// The spacing in pixels; `0` when there is no grid.
    pub fn grid(&self) -> u32 {
        self.grid
    }

    /// Returns the root of the designed form.
    ///
    /// # Returns
    ///
    /// The `Widget`'s ID.
    pub fn root(&self) -> WidgetId {
        self.root
    }

    /// Returns the snap distance.
    ///
    /// # Returns
    ///
    /// The distance in pixels; `0` when snapping is off.
    pub fn snap_distance(&self) -> u32 {
        self.snap_distance
    }
}

/// One of the eight squares on a selected `Widget`'s outline; dragging it resizes the `Widget`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    /// The upper left-hand corner.
    TopLeft,
    /// The middle of the top edge.
    Top,
    /// The upper right-hand corner.
    TopRight,
    /// The middle of the right edge.
    Right,
    /// The lower right-hand corner.
    BottomRight,
    /// The middle of the bottom edge.
    Bottom,
    /// The lower left-hand corner.
    BottomLeft,
    /// The middle of the left edge.
    Left,
}

impl Handle {
    /// Every handle, clockwise from the upper left-hand corner.
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Returns which edges the handle moves.
    ///
    /// # Returns
    ///
    /// The horizontal edge (`-1` left, `0` none, `1` right) and the vertical edge (`-1` top,
    /// `0` none, `1` bottom).
    fn edges(self) -> (i32, i32) {
        match self {
            Handle::TopLeft => (-1, -1),
            Handle::Top => (0, -1),
            Handle::TopRight => (1, -1),
            Handle::Right => (1, 0),
            Handle::BottomRight => (1, 1),
            Handle::Bottom => (0, 1),
            Handle::BottomLeft => (-1, 1),
            Handle::Left => (-1, 0),
        }
    }

    /// Returns where the handle is drawn and pressed for a `Widget`.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The selected `Widget`'s rectangle, in window coordinates.
    ///
    /// # Returns
    ///
    /// The handle's square, [`HANDLE_SIZE`] on a side, centered on the selection outline.
    pub fn rect(self, bounds: Rect) -> Rect {
        let outline = selection_bounds(bounds);
        let (horizontal, vertical) = self.edges();
        let inset = (SELECTION_WIDTH / 2) as i32;
        let along = |edge: i32, start: i32, length: u32| match edge {
            -1 => start + inset,
            0 => start + (length / 2) as i32,
            _ => start + length as i32 - inset,
        };
        let half = (HANDLE_SIZE / 2) as i32;

        Rect::new(
            along(horizontal, outline.x, outline.w) - half,
            along(vertical, outline.y, outline.h) - half,
            HANDLE_SIZE,
            HANDLE_SIZE,
        )
    }

    /// Returns the pointer shape shown over the handle.
    ///
    /// # Returns
    ///
    /// The resize shape along the direction the handle moves.
    pub fn pointer_shape(self) -> PointerShape {
        match self {
            Handle::TopLeft | Handle::BottomRight => PointerShape::ResizeNWSE,
            Handle::TopRight | Handle::BottomLeft => PointerShape::ResizeNESW,
            Handle::Top | Handle::Bottom => PointerShape::ResizeNS,
            Handle::Left | Handle::Right => PointerShape::ResizeEW,
        }
    }

    /// Resizes a rectangle as dragging the handle does.  The edges the handle does not touch stay
    /// where they are, and neither side gets smaller than [`MIN_DESIGN_SIZE`].
    ///
    /// # Arguments
    ///
    /// * `start` - The rectangle when the drag began.
    /// * `dx` - How far the pointer has moved to the right.
    /// * `dy` - How far the pointer has moved down.
    ///
    /// # Returns
    ///
    /// The resized rectangle.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::design::Handle;
    /// use pushrod::geometry::rect;
    ///
    /// let start = rect(10, 10, 100, 40);
    ///
    /// assert_eq!(Handle::Right.resize(start, 20, 99), rect(10, 10, 120, 40));
    /// assert_eq!(Handle::TopLeft.resize(start, 5, 5), rect(15, 15, 95, 35));
    /// ```
    pub fn resize(self, start: Rect, dx: i32, dy: i32) -> Rect {
        let (horizontal, vertical) = self.edges();
        let min = i64::from(MIN_DESIGN_SIZE);
        let stretch = |edge: i32, origin: i32, length: u32, delta: i32| {
            let (mut near, mut far) = (
                i64::from(origin),
                i64::from(origin) + i64::from(length).max(min),
            );

            match edge {
                -1 => near = (near + i64::from(delta)).min(far - min),
                1 => far = (far + i64::from(delta)).max(near + min),
                _ => {}
            }

            (near as i32, (far - near) as u32)
        };
        let (x, w) = stretch(horizontal, start.x, start.w, dx);
        let (y, h) = stretch(vertical, start.y, start.h, dy);

        Rect::new(x, y, w, h)
    }
}

/// Returns the outer rectangle of a selected `Widget`'s outline.
///
/// # Arguments
///
/// * `bounds` - The `Widget`'s rectangle, in window coordinates.
///
/// # Returns
///
/// `bounds` grown by [`SELECTION_MARGIN`] on every side.
pub fn selection_bounds(bounds: Rect) -> Rect {
    let margin = SELECTION_MARGIN;

    Rect::new(
        bounds.x - margin as i32,
        bounds.y - margin as i32,
        bounds.w + margin * 2,
        bounds.h + margin * 2,
    )
}

/// Returns the four bars of a selected `Widget`'s outline: top, bottom, left, right.
///
/// # Arguments
///
/// * `bounds` - The `Widget`'s rectangle, in window coordinates.
///
/// # Returns
///
/// The bars, each [`SELECTION_WIDTH`] thick, along the inside of [`selection_bounds`].
pub fn selection_outline(bounds: Rect) -> [Rect; 4] {
    let outer = selection_bounds(bounds);
    let width = SELECTION_WIDTH;

    [
        Rect::new(outer.x, outer.y, outer.w, width),
        Rect::new(outer.x, outer.y + (outer.h - width) as i32, outer.w, width),
        Rect::new(outer.x, outer.y, width, outer.h),
        Rect::new(outer.x + (outer.w - width) as i32, outer.y, width, outer.h),
    ]
}

/// Where a moved `Widget` snaps along one axis; see [`snap_axis`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snap {
    /// How far to shift the moved `Widget` so it lines up.
    pub delta: i32,
    /// The coordinate of the alignment guide to draw.
    pub line: i32,
    /// The index, in the `others` given to [`snap_axis`], of the span it lines up with.
    pub other: usize,
}

/// Finds the nearest alignment between a moved span and other spans along one axis.  The start,
/// center, and end of the moved span are compared with the start, center, and end of each other
/// span.
///
/// # Arguments
///
/// * `moving` - The moved `Widget`'s start coordinate and length.
/// * `others` - The start coordinate and length of each span it may line up with.
/// * `distance` - The farthest an alignment may be, in pixels; `0` finds none.
///
/// # Returns
///
/// The nearest alignment within `distance`, or `None`.  Of two equally near, the first found
/// wins: earlier spans before later ones, and starts before centers before ends.
///
/// # Examples
///
/// ```rust
/// use pushrod::design::snap_axis;
///
/// // A span at 103 lines its start up with the span that starts at 100.
/// let snap = snap_axis((103, 50), &[(100, 80)], 4).unwrap();
///
/// assert_eq!((snap.delta, snap.line, snap.other), (-3, 100, 0));
/// assert!(snap_axis((120, 50), &[(100, 10)], 4).is_none());
/// ```
pub fn snap_axis(moving: (i32, u32), others: &[(i32, u32)], distance: u32) -> Option<Snap> {
    /// Returns the start, center, and end of a span.
    fn marks((start, length): (i32, u32)) -> [i32; 3] {
        [
            start,
            start.saturating_add((length / 2) as i32),
            start.saturating_add(length as i32),
        ]
    }

    let mut best: Option<Snap> = None;

    for (other, span) in others.iter().enumerate() {
        for (edge, target) in marks(*span).into_iter().enumerate() {
            for mark in marks(moving) {
                let delta = target.saturating_sub(mark);

                if delta.unsigned_abs() <= distance
                    && distance > 0
                    && best.is_none_or(|b| delta.unsigned_abs() < b.delta.unsigned_abs())
                {
                    // An end is one past the last pixel, so its guide is drawn on that pixel.
                    let line = if edge == 2 && span.1 > 0 {
                        target - 1
                    } else {
                        target
                    };

                    best = Some(Snap { delta, line, other });
                }
            }
        }
    }

    best
}

/// Rounds a coordinate to the nearest grid line.
///
/// # Arguments
///
/// * `value` - The coordinate, relative to the grid's origin.
/// * `grid` - The grid's spacing; `0` or `1` leaves the value as it is.
///
/// # Returns
///
/// The nearest multiple of `grid`; halfway rounds up.
///
/// # Examples
///
/// ```rust
/// use pushrod::design::snap_to_grid;
///
/// assert_eq!(snap_to_grid(13, 8), 16);
/// assert_eq!(snap_to_grid(11, 8), 8);
/// assert_eq!(snap_to_grid(-3, 8), 0);
/// assert_eq!(snap_to_grid(13, 0), 13);
/// ```
pub fn snap_to_grid(value: i32, grid: u32) -> i32 {
    if grid <= 1 {
        return value;
    }

    let grid = grid.min(i32::MAX as u32) as i32;

    value.saturating_add(grid / 2).div_euclid(grid) * grid
}

/// Returns the dots of a dotted alignment guide: every other pixel of a one-pixel line.
///
/// # Arguments
///
/// * `guide` - The guide, a one-pixel-wide or one-pixel-high rectangle in window coordinates.
///
/// # Returns
///
/// One-pixel rectangles, one per dot; empty when `guide` is empty.
///
/// # Examples
///
/// ```rust
/// use pushrod::design::guide_dots;
/// use pushrod::geometry::Rect;
///
/// let dots = guide_dots(Rect::new(10, 0, 1, 5));
///
/// assert_eq!(dots, vec![Rect::new(10, 0, 1, 1), Rect::new(10, 2, 1, 1), Rect::new(10, 4, 1, 1)]);
/// assert!(guide_dots(Rect::new(0, 0, 0, 5)).is_empty());
/// ```
pub fn guide_dots(guide: Rect) -> Vec<Rect> {
    if guide.w == 0 || guide.h == 0 {
        return Vec::new();
    }

    let mut dots = Vec::new();

    for dy in (0..guide.h).step_by(2) {
        for dx in (0..guide.w).step_by(2) {
            dots.push(Rect::new(guide.x + dx as i32, guide.y + dy as i32, 1, 1));
        }
    }

    dots
}

/// Where a `Widget` sits in the tree: its parent, its place among its siblings, its origin, and
/// its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// The parent `Widget`.
    pub parent: WidgetId,
    /// The position among the parent's children (`0` is drawn first).
    pub index: usize,
    /// The upper left-hand corner, relative to the parent.
    pub origin: Point,
    /// The size.  A parent with a layout may resize the `Widget`; taking the move back restores
    /// the size it had.
    pub size: Size,
}

/// What kind of change a [`DesignEdit`] made; carried by
/// [`EngineEvent::DesignChanged`](crate::event::EngineEvent::DesignChanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DesignChangeKind {
    /// The `Widget` moved within its parent.
    Moved,
    /// The `Widget`'s size changed (its origin may have changed too).
    Resized,
    /// The `Widget` moved to another parent.
    Reparented,
    /// The `Widget` changed place among its siblings.
    Restacked,
    /// One of the `Widget`'s properties changed.
    Property,
    /// The container's layout manager, or its spacing or margin, changed.
    Layout,
    /// The `Widget`'s stretch, alignment, or margin inside its container's layout changed.
    LayoutParams,
}

/// One undoable change to a designed form.
///
/// An edit records the state before and after the change, so it can be applied, taken back, and
/// applied again.  Build one with the constructors ([`DesignEdit::move_to`],
/// [`DesignEdit::resize`], [`DesignEdit::reparent`], [`DesignEdit::restack`],
/// [`DesignEdit::property`], [`DesignEdit::layout`], [`DesignEdit::layout_params`]), which read
/// the "before" state from the tree, then push it with
/// [`Ui::push_command`](crate::engine::Ui::push_command).  The edits the pointer makes in design
/// mode are recorded for you.
///
/// Applying an edit queues one
/// [`EngineEvent::DesignChanged`](crate::event::EngineEvent::DesignChanged) per `Widget` changed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DesignEdit {
    /// The `Widget`'s origin, size, or both change.
    Geometry {
        /// The `Widget`.
        id: WidgetId,
        /// Its origin (relative to its parent) and size before.
        before: Rect,
        /// Its origin and size after.
        after: Rect,
    },
    /// The `Widget` moves to another parent.
    Reparent {
        /// The `Widget`.
        id: WidgetId,
        /// Where it was.
        before: Placement,
        /// Where it goes.
        after: Placement,
    },
    /// The `Widget` changes place among its siblings, which reorders a row or column.
    Restack {
        /// The `Widget`.
        id: WidgetId,
        /// Its position among its siblings before.
        before: usize,
        /// Its position after.
        after: usize,
    },
    /// A property changes.
    Property {
        /// The `Widget`.
        id: WidgetId,
        /// The property's name.
        name: String,
        /// The value before.
        before: PropertyValue,
        /// The value after.
        after: PropertyValue,
    },
    /// The container's layout changes: another manager, none, or other spacing and margin.
    Layout {
        /// The container.
        id: WidgetId,
        /// The layout before; kind `0` is none.
        before: LayoutSpec,
        /// The layout after; kind `0` is none.
        after: LayoutSpec,
        /// Each child's origin (relative to the container) and size when the edit was built.
        /// A layout moves and may resize the children, so the edit puts them back here before
        /// the layout it sets arranges them: taking the edit back restores what the layout
        /// overwrote.
        children: Vec<(WidgetId, Rect)>,
    },
    /// The `Widget`'s stretch, alignment, or margin inside its container's layout changes.
    LayoutParams {
        /// The `Widget`.
        id: WidgetId,
        /// The parameters before.
        before: LayoutParams,
        /// The parameters after.
        after: LayoutParams,
    },
    /// Several edits made as one undo step, such as moving a selection of `Widget`s.
    Group(Vec<DesignEdit>),
}

impl DesignEdit {
    /// Builds the edit that changes a `Widget`'s origin and size.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `after` - Its new origin (relative to its parent) and size.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist.
    pub fn geometry(widgets: &WidgetCache, id: WidgetId, after: Rect) -> Result<Self> {
        let widget = widgets.get(id).ok_or(Error::UnknownWidget { id })?;
        let (origin, size) = (widget.get_origin(), widget.get_size());

        Ok(DesignEdit::Geometry {
            id,
            before: Rect::new(origin.x, origin.y, size.w, size.h),
            after,
        })
    }

    /// Builds the edit that moves a `Widget` within its parent.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `origin` - Its new upper left-hand corner, relative to its parent.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist.
    pub fn move_to(widgets: &WidgetCache, id: WidgetId, origin: Point) -> Result<Self> {
        let size = widgets
            .get(id)
            .ok_or(Error::UnknownWidget { id })?
            .get_size();

        Self::geometry(widgets, id, Rect::new(origin.x, origin.y, size.w, size.h))
    }

    /// Builds the edit that resizes a `Widget`, keeping its origin.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `size` - Its new size.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist.
    pub fn resize(widgets: &WidgetCache, id: WidgetId, size: Size) -> Result<Self> {
        let origin = widgets
            .get(id)
            .ok_or(Error::UnknownWidget { id })?
            .get_origin();

        Self::geometry(widgets, id, Rect::new(origin.x, origin.y, size.w, size.h))
    }

    /// Builds the edit that moves a `Widget`, with its descendants, to another parent.  The edit
    /// records the `Widget`'s size too: a new parent with a layout may resize it, and taking the
    /// edit back gives it its size back.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `parent` - Its new parent.
    /// * `index` - Its position among the new parent's children; `None` puts it on top (last).
    /// * `origin` - Its upper left-hand corner, relative to the new parent.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if either ID does not exist, and [`Error::Tree`] if `id` is the
    /// window's root, a composite's part, or `parent` is `id` or inside it.
    pub fn reparent(
        widgets: &WidgetCache,
        id: WidgetId,
        parent: WidgetId,
        index: Option<usize>,
        origin: Point,
    ) -> Result<Self> {
        let widget = widgets.get(id).ok_or(Error::UnknownWidget { id })?;
        let size = widget.get_size();
        let before = Placement {
            parent: widget.get_parent(),
            index: widgets
                .stacking_index(id)
                .ok_or_else(|| Error::tree(id, "the root cannot be moved"))?,
            origin: widget.get_origin(),
            size,
        };

        if widgets.get(parent).is_none() {
            return Err(Error::UnknownWidget { id: parent });
        }

        if parent == id || widgets.ancestors(parent).contains(&id) {
            return Err(Error::tree(
                id,
                format!("cannot move into its own subtree (widget {parent})"),
            ));
        }

        if widgets.is_part(id) {
            return Err(Error::tree(
                id,
                "is a composite's part; remove it from the composite instead",
            ));
        }

        // Among the new parent's other children: it leaves the list first when it is in it.
        let others = widgets
            .children_of(parent)
            .iter()
            .filter(|&&child| child != id)
            .count();

        Ok(DesignEdit::Reparent {
            id,
            before,
            after: Placement {
                parent,
                index: index.map_or(others, |index| index.min(others)),
                origin,
                size,
            },
        })
    }

    /// Builds the edit that moves a `Widget` among its siblings.  In a row or column this
    /// reorders the children; without a layout it changes which sibling is drawn on top.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `index` - Its new position among its siblings; past the end means last.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist, and [`Error::Tree`] if it is the window's
    /// root, which has no siblings.
    pub fn restack(widgets: &WidgetCache, id: WidgetId, index: usize) -> Result<Self> {
        let widget = widgets.get(id).ok_or(Error::UnknownWidget { id })?;
        let before = widgets
            .stacking_index(id)
            .ok_or_else(|| Error::tree(id, "the root has no siblings"))?;
        let last = widgets
            .children_of(widget.get_parent())
            .len()
            .saturating_sub(1);

        Ok(DesignEdit::Restack {
            id,
            before,
            after: index.min(last),
        })
    }

    /// Builds the edit that sets one of a `Widget`'s properties.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `name` - The property's name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist, and [`Error::Property`] if the `Widget`
    /// has no property of that name.
    pub fn property(
        widgets: &WidgetCache,
        id: WidgetId,
        name: &str,
        value: PropertyValue,
    ) -> Result<Self> {
        let before = widgets
            .get(id)
            .ok_or(Error::UnknownWidget { id })?
            .properties()
            .into_iter()
            .find(|property| property.name == name)
            .ok_or_else(|| Error::property(name, format!("widget {id} has no such property")))?
            .value;

        Ok(DesignEdit::Property {
            id,
            name: name.to_string(),
            before,
            after: value,
        })
    }

    /// Builds the edit that chooses a container's layout, or changes its spacing and margin.
    /// The layout is described as a form file stores it (see `docs/FORM_FORMAT.md`): kind `0`
    /// is none, `1` a column, and `2` a row, each with the parameters spacing and margin.
    ///
    /// The edit also records where the container's children are now.  A layout moves and may
    /// resize them, so taking the edit back puts each child back where it was.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The container.
    /// * `layout` - The new layout.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist.  [`Error::Property`] if the container's
    /// present layout cannot be described (an application's own layout manager, or settings a
    /// form file cannot store), because the edit could not be undone.
    pub fn layout(widgets: &WidgetCache, id: WidgetId, layout: LayoutSpec) -> Result<Self> {
        let widget = widgets.get(id).ok_or(Error::UnknownWidget { id })?;
        let before = match widget.core().layout_ref() {
            None => LayoutSpec::default(),
            Some(current) => current
                .form_spec()
                .map(|(kind, params)| LayoutSpec { kind, params })
                .ok_or_else(|| {
                    Error::property(
                        "layout",
                        format!("widget {id} has a layout that a form cannot describe"),
                    )
                })?,
        };

        let children = widgets
            .children_of(id)
            .iter()
            .filter_map(|&child| {
                let widget = widgets.get(child)?;
                let (origin, size) = (widget.get_origin(), widget.get_size());

                Some((child, Rect::new(origin.x, origin.y, size.w, size.h)))
            })
            .collect();

        Ok(DesignEdit::Layout {
            id,
            before,
            after: layout,
            children,
        })
    }

    /// Builds the edit that sets a `Widget`'s stretch, alignment, and margin inside its
    /// container's layout.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The `Widget`.
    /// * `params` - The new parameters.
    ///
    /// # Returns
    ///
    /// The edit; it is not applied yet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if `id` does not exist.
    pub fn layout_params(
        widgets: &WidgetCache,
        id: WidgetId,
        params: LayoutParams,
    ) -> Result<Self> {
        let before = widgets
            .get(id)
            .ok_or(Error::UnknownWidget { id })?
            .layout_params();

        Ok(DesignEdit::LayoutParams {
            id,
            before,
            after: params,
        })
    }

    /// Returns whether the edit changes nothing.
    ///
    /// # Returns
    ///
    /// `true` if the state before and after are the same (for a group, if every edit in it is).
    pub fn is_noop(&self) -> bool {
        match self {
            DesignEdit::Geometry { before, after, .. } => before == after,
            DesignEdit::Reparent { before, after, .. } => before == after,
            DesignEdit::Restack { before, after, .. } => before == after,
            DesignEdit::Property { before, after, .. } => before == after,
            DesignEdit::Layout { before, after, .. } => before == after,
            DesignEdit::LayoutParams { before, after, .. } => before == after,
            DesignEdit::Group(edits) => edits.iter().all(DesignEdit::is_noop),
        }
    }

    /// Returns the kind of change the edit makes.
    ///
    /// # Returns
    ///
    /// The kind, or `None` for a group, whose edits each have their own.
    pub fn kind(&self) -> Option<DesignChangeKind> {
        Some(match self {
            DesignEdit::Geometry { before, after, .. } => {
                if (before.w, before.h) == (after.w, after.h) {
                    DesignChangeKind::Moved
                } else {
                    DesignChangeKind::Resized
                }
            }
            DesignEdit::Reparent { .. } => DesignChangeKind::Reparented,
            DesignEdit::Restack { .. } => DesignChangeKind::Restacked,
            DesignEdit::Property { .. } => DesignChangeKind::Property,
            DesignEdit::Layout { .. } => DesignChangeKind::Layout,
            DesignEdit::LayoutParams { .. } => DesignChangeKind::LayoutParams,
            DesignEdit::Group(_) => return None,
        })
    }

    /// Returns the `Widget` the edit changes.
    ///
    /// # Returns
    ///
    /// The ID, or `None` for a group.
    pub fn widget(&self) -> Option<WidgetId> {
        match self {
            DesignEdit::Geometry { id, .. }
            | DesignEdit::Reparent { id, .. }
            | DesignEdit::Restack { id, .. }
            | DesignEdit::Property { id, .. }
            | DesignEdit::Layout { id, .. }
            | DesignEdit::LayoutParams { id, .. } => Some(*id),
            DesignEdit::Group(_) => None,
        }
    }

    /// Returns the edit that takes this one back: the same change with before and after
    /// exchanged.  A layout edit keeps the children's recorded places.  A group is inverted edit
    /// by edit, in reverse order.
    ///
    /// # Returns
    ///
    /// The inverse edit.
    pub fn inverted(&self) -> Self {
        match self.clone() {
            DesignEdit::Geometry { id, before, after } => DesignEdit::Geometry {
                id,
                before: after,
                after: before,
            },
            DesignEdit::Reparent { id, before, after } => DesignEdit::Reparent {
                id,
                before: after,
                after: before,
            },
            DesignEdit::Restack { id, before, after } => DesignEdit::Restack {
                id,
                before: after,
                after: before,
            },
            DesignEdit::Property {
                id,
                name,
                before,
                after,
            } => DesignEdit::Property {
                id,
                name,
                before: after,
                after: before,
            },
            DesignEdit::Layout {
                id,
                before,
                after,
                children,
            } => DesignEdit::Layout {
                id,
                before: after,
                after: before,
                children,
            },
            DesignEdit::LayoutParams { id, before, after } => DesignEdit::LayoutParams {
                id,
                before: after,
                after: before,
            },
            DesignEdit::Group(edits) => {
                DesignEdit::Group(edits.iter().rev().map(DesignEdit::inverted).collect())
            }
        }
    }

    /// Describes the edit for an Undo menu entry or a log.
    ///
    /// # Returns
    ///
    /// A short description, such as "Move" or "Change text".
    pub fn describe(&self) -> String {
        match self {
            DesignEdit::Geometry { .. } if self.kind() == Some(DesignChangeKind::Moved) => {
                "Move".to_string()
            }
            DesignEdit::Geometry { .. } => "Resize".to_string(),
            DesignEdit::Reparent { .. } => "Move to container".to_string(),
            DesignEdit::Restack { .. } => "Reorder".to_string(),
            DesignEdit::Property { name, .. } => format!("Change {name}"),
            DesignEdit::Layout { .. } => "Change layout".to_string(),
            DesignEdit::LayoutParams { .. } => "Change layout settings".to_string(),
            DesignEdit::Group(edits) => match edits.as_slice() {
                [only] => only.describe(),
                edits => format!("Edit {} widgets", edits.len()),
            },
        }
    }
}

impl<S> Command<S> for DesignEdit {
    /// Describes the edit; see [`DesignEdit::describe`].
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.describe()
    }

    /// Makes the change.  A `Widget` that has been removed since is left alone, and the failure
    /// is logged.
    ///
    /// # Arguments
    ///
    /// * `_state` - Unused.
    /// * `ui` - The handle to the window's `Widget`s.
    fn apply(&mut self, _state: &mut S, ui: &mut Ui<S>) {
        if let Err(error) = ui.widgets().apply_design_edit(self) {
            log::warn!("design edit not applied: {error}");
        }
    }

    /// Takes the change back.  A `Widget` that has been removed since is left alone, and the
    /// failure is logged.
    ///
    /// # Arguments
    ///
    /// * `_state` - Unused.
    /// * `ui` - The handle to the window's `Widget`s.
    fn revert(&mut self, _state: &mut S, ui: &mut Ui<S>) {
        if let Err(error) = ui.widgets().apply_design_edit(&self.inverted()) {
            log::warn!("design edit not reverted: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::rect;

    #[test]
    fn handles_sit_on_the_outline_around_the_widget() {
        let bounds = rect(100, 50, 80, 20);
        let outline = selection_bounds(bounds);

        assert_eq!(outline, rect(97, 47, 86, 26));
        assert_eq!(Handle::TopLeft.rect(bounds), rect(95, 45, 6, 6));
        assert_eq!(Handle::BottomRight.rect(bounds), rect(179, 69, 6, 6));
        assert_eq!(Handle::Top.rect(bounds), rect(137, 45, 6, 6));

        // No two handles overlap on a widget of an ordinary size.
        for a in Handle::ALL {
            for b in Handle::ALL {
                if a != b {
                    assert!(a.rect(bounds).intersection(&b.rect(bounds)).is_none());
                }
            }
        }
    }

    #[test]
    fn the_outline_has_four_bars_inside_its_bounds() {
        let [top, bottom, left, right] = selection_outline(rect(10, 10, 20, 10));

        assert_eq!(top, rect(7, 7, 26, 2));
        assert_eq!(bottom, rect(7, 21, 26, 2));
        assert_eq!(left, rect(7, 7, 2, 16));
        assert_eq!(right, rect(31, 7, 2, 16));
    }

    #[test]
    fn each_handle_moves_only_its_edges() {
        let start = rect(10, 20, 100, 50);

        assert_eq!(Handle::Top.resize(start, 9, -5), rect(10, 15, 100, 55));
        assert_eq!(Handle::Bottom.resize(start, 9, 5), rect(10, 20, 100, 55));
        assert_eq!(Handle::Left.resize(start, -10, 9), rect(0, 20, 110, 50));
        assert_eq!(
            Handle::BottomLeft.resize(start, 10, 10),
            rect(20, 20, 90, 60)
        );
        assert_eq!(
            Handle::TopRight.resize(start, 10, 10),
            rect(10, 30, 110, 40)
        );
    }

    #[test]
    fn a_resize_stops_at_the_smallest_size() {
        let start = rect(10, 20, 100, 50);

        assert_eq!(
            Handle::Left.resize(start, 500, 0),
            rect(110 - MIN_DESIGN_SIZE as i32, 20, MIN_DESIGN_SIZE, 50)
        );
        assert_eq!(
            Handle::Bottom.resize(start, 0, -500),
            rect(10, 20, 100, MIN_DESIGN_SIZE)
        );
    }

    #[test]
    fn handles_show_the_resize_shape_of_their_direction() {
        assert_eq!(Handle::Top.pointer_shape(), PointerShape::ResizeNS);
        assert_eq!(Handle::Left.pointer_shape(), PointerShape::ResizeEW);
        assert_eq!(Handle::TopLeft.pointer_shape(), PointerShape::ResizeNWSE);
        assert_eq!(Handle::TopRight.pointer_shape(), PointerShape::ResizeNESW);
    }

    #[test]
    fn snapping_picks_the_nearest_mark() {
        // The moved span's end (150) is 2 from the other's end (152); its start is 4 away.
        let snap = snap_axis((100, 50), &[(104, 48)], 4).unwrap();

        assert_eq!(snap.delta, 2);
        assert_eq!(snap.line, 151);

        // Centers line up.
        let snap = snap_axis((11, 20), &[(0, 40)], 4).unwrap();

        assert_eq!((snap.delta, snap.line), (-1, 20));
    }

    #[test]
    fn snapping_is_off_at_distance_zero_and_out_of_reach() {
        assert!(snap_axis((100, 50), &[(100, 50)], 0).is_none());
        assert!(snap_axis((100, 50), &[(300, 50)], 4).is_none());
        assert!(snap_axis((100, 50), &[], 4).is_none());
    }

    #[test]
    fn an_edit_inverts_and_describes_itself() {
        let edit = DesignEdit::Geometry {
            id: 3,
            before: rect(0, 0, 10, 10),
            after: rect(5, 5, 10, 10),
        };

        assert_eq!(edit.kind(), Some(DesignChangeKind::Moved));
        assert_eq!(edit.describe(), "Move");
        assert_eq!(edit.widget(), Some(3));
        assert!(!edit.is_noop());
        assert_eq!(edit.inverted().inverted(), edit);

        let resize = DesignEdit::Geometry {
            id: 3,
            before: rect(0, 0, 10, 10),
            after: rect(0, 0, 20, 10),
        };

        assert_eq!(resize.describe(), "Resize");

        let group = DesignEdit::Group(vec![edit.clone(), resize.clone()]);

        assert_eq!(group.describe(), "Edit 2 widgets");
        assert_eq!(group.kind(), None);
        assert_eq!(
            group.inverted(),
            DesignEdit::Group(vec![resize.inverted(), edit.inverted()])
        );
        assert!(DesignEdit::Group(Vec::new()).is_noop());
    }
}
