// Node Graph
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

//! # Node graph editor
//!
//! Nodes with typed input and output ports, joined by curved wires, on a surface that pans and
//! zooms the way the [canvas view](crate::canvas_view) does: the editor of a workflow, an audio
//! or shader graph, or a visual way to wire up behaviors.
//!
//! A [`NodeGraph`] shows [`Node`]s, each a titled box with its inputs down the left side and its
//! outputs down the right, and [`Wire`]s, each from an output to an input.  The application
//! owns the graph: it gives the widget the nodes and wires to show, numbers the nodes, and
//! decides what they mean.  The widget lets the user edit what is shown, and reports every edit
//! as a list of [`GraphEdit`]s in a [`GraphEdited`] event, for the application to make the same
//! change to its own model (or it reads [`NodeGraph::nodes`] and [`NodeGraph::wires`] again).
//!
//! - **Wiring:** dragging from a port to a port connects them, if they are compatible: an
//!   output and an input, on two nodes, whose types ([`Port::kind`]) have the same name.  While
//!   a wire is dragged, the ports it cannot go to are dithered, and it snaps to one it can.  An
//!   input takes one wire, so a wire dropped on a wired input replaces the wire there; an
//!   output takes any number.  Dragging from a wired input picks its wire up: drop it on
//!   another input to move it, or on empty space to remove it.
//! - **Selecting and moving:** as on the canvas view.  A click selects a node (Shift or Ctrl
//!   adds or removes it), dragging on empty space draws a rubber band, and dragging a selected
//!   node moves the selection, live or as dotted outlines (the drawing mode); the arrow keys
//!   nudge it.  A selected node's title bar is inverted.
//! - **Editing:** Delete removes the selected nodes and their wires; Ctrl+C, Ctrl+X, and
//!   Ctrl+V copy, cut, and paste them, with the wires between them; Ctrl+A selects every node.
//!   Pasted nodes get numbers no node has.
//! - **Undo:** Ctrl+Z undoes the last edit and Ctrl+Y or Ctrl+Shift+Z makes it again
//!   ([`NodeGraph::undo`], [`NodeGraph::redo`]).  An undo is reported as the edits that undo.
//! - **Panning and zooming:** the wheel scrolls (Shift+wheel sideways), Ctrl+wheel zooms around
//!   the pointer, and dragging with the middle button, or the left button while Space is held,
//!   pans.  The zoom limits, the steps, the grid ([`CanvasGrid`]), and the [`ViewChanged`]
//!   event are the canvas view's.
//! - **Minimap:** a small picture of the whole content in the lower right-hand corner, with the
//!   nodes and the part in view; pressing or dragging in it brings that part into view.
//! - **Only what is visible is painted:** nodes and wires outside the viewport are skipped, and
//!   text too small to read is left out, so a graph of hundreds of nodes pans and zooms
//!   smoothly.
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | [`GraphEdited`] `{ id, edits, cause }` (custom payload) | the user edited the graph, or undid or redid an edit | [`NodeGraphCallbacks::on_graph_edit`] |
//! | `SelectionChanged { id }` (standard) | the selection changed | the core `Engine::on_selection_change`; read [`NodeGraph::selection`] |
//! | [`ViewChanged`] `{ id, zoom, offset }` (custom payload) | the user zoomed or panned | [`CanvasViewCallbacks::on_view_change`](crate::canvas_view::CanvasViewCallbacks::on_view_change) |
//!
//! Changing the graph or the view from code posts no event.  Changing the graph from code also
//! forgets the undo steps, since they may no longer fit it.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Idle
//!     Idle --> Wiring: press on a port
//!     Idle --> Moving: press on a node (SelectionChanged if it was not selected)
//!     Idle --> Banding: press on empty space
//!     Idle --> Panning: middle button, Space and the left button, or a press in the minimap
//!     Wiring --> Idle: release on a compatible port (GraphEdited), elsewhere, or Escape
//!     Moving --> Idle: release (GraphEdited if it moved), or Escape
//!     Banding --> Idle: release (SelectionChanged if it changed), or Escape
//!     Panning --> Idle: release (ViewChanged as it pans)
//!     Idle --> Idle: Delete, cut, paste, undo, redo, arrow keys (GraphEdited)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::node_graph::{Node, NodeGraph, NodeGraphCallbacks, Wire};
//!
//! let mut engine: Engine<usize> = Engine::new(size(640, 480), 30);
//! let mut graph = NodeGraph::new(size(2000, 1500)).at(10, 10).size(600, 400);
//!
//! graph.add_node(Node::new(1, "Source").at(40, 40).output("Value", "number"));
//! graph.add_node(
//!     Node::new(2, "Double")
//!         .at(240, 40)
//!         .input("In", "number")
//!         .output("Out", "number"),
//! );
//! graph.add_node(Node::new(3, "Label").at(440, 40).input("Text", "text"));
//!
//! assert!(graph.add_wire(Wire::new(1, 0, 2, 0)));
//! // A number does not go into a text port.
//! assert!(!graph.can_connect(Wire::new(2, 0, 3, 0)));
//! assert!(!graph.add_wire(Wire::new(2, 0, 3, 0)));
//!
//! let graph = engine.add_widget(graph);
//!
//! // Count the edits the user makes; `edited.edits` says what each one was.
//! engine.on_graph_edit(graph, |count, _ui, _id, edited| *count += edited.edits.len());
//! ```

mod layout;
mod model;

use std::collections::{HashMap, HashSet};

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};

use crate::canvas_view::{
    BACKGROUND, BORDER, CanvasGrid, DRAG_THRESHOLD, INK, ViewChanged, WHEEL_STEP, ZOOM_STEP,
    clamp_zoom, dotted_rect, inner_size, paint_grid, snap_to, spanning,
};
use model::Graph;

pub use model::{GraphEdit, Node, Port, PortSide, Wire};

/// The size of a node graph until [`NodeGraph::size`] sets one.
pub const DEFAULT_SIZE: Size = Size { w: 480, h: 320 };

/// The content size a node graph registered as `extra.node_graph` has unless its properties
/// say otherwise.
pub const DEFAULT_CONTENT_SIZE: Size = Size { w: 4000, h: 3000 };

/// The most undo steps kept; older ones are forgotten.
const UNDO_LIMIT: usize = 200;

/// How far down and to the right of the copied nodes a paste puts its nodes, in content pixels;
/// each further paste goes as far again.
const PASTE_STEP: i32 = 20;

/// The fill of a node's title bar.
const TITLE_FILL: Color = Color::RGB(235, 235, 235);

/// A node in the minimap.
const MAP_NODE: Color = Color::RGB(150, 150, 150);

/// The font size of titles and port names at a zoom factor of 1.
const TEXT_SIZE: f32 = 12.0;

/// The smallest font size drawn: text that would be smaller is left out.
const MIN_TEXT_SIZE: f32 = 6.0;

/// The space between a node's edge, or a port, and text, in content pixels.
const TEXT_PAD: f32 = 5.0;

/// The largest size the minimap takes, in pixels.
const MINIMAP_MOST: Size = Size { w: 120, h: 90 };

/// The space between the minimap and the viewport's edges, in pixels.
const MINIMAP_MARGIN: u32 = 6;

/// The events a node graph emits, for the registry.
pub const NODE_GRAPH_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "GraphEdited",
        "The user edited the graph, or undid or redid an edit.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("edits", "Vec<GraphEdit>"),
            PayloadField::new("cause", "EditCause"),
        ],
    )
    .default_event()
    .with_callback("on_graph_edit"),
    EventInfo::new(
        "SelectionChanged",
        "The selection changed.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_selection_change"),
    EventInfo::new(
        "ViewChanged",
        "The user zoomed or panned.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("zoom", "f32"),
            PayloadField::new("offset", "Point"),
        ],
    )
    .with_callback("on_view_change"),
];

/// Why a [`GraphEdited`] event was posted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditCause {
    /// The user edited the graph: wired, moved, deleted, cut, or pasted.
    Edit,
    /// The user undid an edit; the edits are the ones that undo it.
    Undo,
    /// The user made an undone edit again.
    Redo,
}

/// Payload of the custom event posted when the user changed the graph.  Receive it with
/// [`NodeGraphCallbacks::on_graph_edit`], or with `Engine::on_custom::<GraphEdited, _>`.  The
/// widget already shows the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdited {
    /// The node graph.
    pub id: WidgetId,
    /// What changed, in the order to make the changes in.
    pub edits: Vec<GraphEdit>,
    /// Whether the user edited, undid, or redid.
    pub cause: EditCause,
}

/// One port of one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PortRef {
    /// The node's number.
    node: u64,
    /// The side the port is on.
    side: PortSide,
    /// The port's place on that side.
    index: usize,
}

/// What is under a point of the viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    /// A port.
    Port(PortRef),
    /// A node's box.
    Node(u64),
    /// Empty space.
    Nothing,
}

/// What the pointer is doing on the graph.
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
    /// Panning the view by dragging in the minimap.
    Map,
    /// Drawing a rubber band over empty space.
    Band {
        /// Where the press was, in content coordinates.
        start: Point,
        /// Where the pointer is, in content coordinates.
        end: Point,
        /// The selection the band adds to (empty unless Shift or Ctrl was held).
        base: Vec<u64>,
        /// The selection when the press came, to tell whether it changed.
        before: Vec<u64>,
    },
    /// Pressing, then dragging, the selected nodes.
    Move {
        /// Where the press was, in viewport coordinates.
        press: Point,
        /// Where the press was, in content coordinates.
        start: Point,
        /// The node pressed.
        primary: u64,
        /// The selected nodes and where they were when the press came.
        origins: Vec<(u64, Rect)>,
        /// How far the nodes have moved, in content pixels.
        delta: Point,
        /// `true` once the pointer moved far enough to drag.
        dragging: bool,
        /// `true` to move the nodes as the pointer moves; `false` to show outlines.
        live: bool,
        /// `true` if a release without a drag leaves only the pressed node selected.
        collapse: bool,
    },
    /// Dragging a wire out of a port.
    Wire {
        /// The port the wire stays on.
        fixed: PortRef,
        /// Where the pointer is, in viewport coordinates.
        at: Point,
        /// The wire picked up from a wired input, which is not drawn while it is dragged.
        detached: Option<Wire>,
    },
}

/// What a node needs to know to draw itself, worked out once for each paint.
struct Shown<'a> {
    /// The ports that have a wire.
    wired: HashSet<PortRef>,
    /// While a wire is dragged: the port it stays on, and the ports it may go to.
    wiring: Option<(PortRef, HashSet<PortRef>)>,
    /// The port the dragged wire has snapped to.
    target: Option<PortRef>,
    /// The text styles and the line height, when text is large enough to draw.
    text: Option<&'a Lettering>,
}

/// The text styles of a paint, at the zoom's font size.
struct Lettering {
    /// Centered, for titles.
    center: TextStyle,
    /// At the left, for input names.
    leading: TextStyle,
    /// At the right, for output names.
    trailing: TextStyle,
    /// The height of a line.
    line: u32,
}

/// A surface of nodes and wires.  See the [module documentation](self).
#[derive(Debug)]
pub struct NodeGraph {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The nodes and wires shown.
    graph: Graph,
    /// The size of the content area, in content pixels.
    content: Size,
    /// The zoom factor.
    zoom: f32,
    /// The zoomed content point wanted at the viewport's upper left-hand corner; see
    /// [`NodeGraph::offset`] for the one shown.
    offset: Point,
    /// The grid.
    grid: CanvasGrid,
    /// `true` to snap moved nodes to the grid.
    snap: bool,
    /// `true` to show the minimap.
    minimap: bool,
    /// The numbers of the selected nodes, in the order selected.
    selection: Vec<u64>,
    /// What the pointer is doing.
    gesture: Gesture,
    /// `true` while Space is held, so the left button pans.
    space: bool,
    /// Where the pointer last was over the viewport, in viewport coordinates.
    pointer: Option<Point>,
    /// The edits that can be undone, oldest first; each step is the edits of one user action.
    undone: Vec<Vec<GraphEdit>>,
    /// The undone steps that can be made again, oldest first.
    redone: Vec<Vec<GraphEdit>>,
    /// The nodes last copied, and the wires between them.
    clipboard: (Vec<Node>, Vec<Wire>),
    /// How many times the copied nodes have been pasted.
    pastes: i32,
}

impl NodeGraph {
    /// Creates an empty node graph, [`DEFAULT_SIZE`] in size: no grid, no snapping, a zoom
    /// factor of 1, and the minimap shown.
    ///
    /// # Arguments
    ///
    /// * `content_size` - The size of the content area the nodes are placed on.
    ///
    /// # Returns
    ///
    /// The node graph.
    pub fn new(content_size: Size) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::FOCUS,
        );

        let mut graph = Self {
            core,
            graph: Graph::default(),
            content: content_size,
            zoom: 1.0,
            offset: point(0, 0),
            grid: CanvasGrid::None,
            snap: false,
            minimap: true,
            selection: Vec::new(),
            gesture: Gesture::Idle,
            space: false,
            pointer: None,
            undone: Vec::new(),
            redone: Vec::new(),
            clipboard: (Vec::new(), Vec::new()),
            pastes: 0,
        };

        graph.set_behavior(Behavior::FOCUSABLE);
        graph.set_color(BACKGROUND);
        // Values flow from left to right in every language: outputs stay on the right.
        graph.set_no_mirror(true);
        graph
    }

    /// Places the node graph.
    ///
    /// # Arguments
    ///
    /// * `x` - Its left edge, relative to its parent.
    /// * `y` - Its top edge, relative to its parent.
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sizes the node graph: its viewport and border on screen, not its content.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the zoom factor.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept within the canvas view's limits
    ///   ([`MIN_ZOOM`](crate::canvas_view::MIN_ZOOM) to
    ///   [`MAX_ZOOM`](crate::canvas_view::MAX_ZOOM)).
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.set_zoom(zoom);
        self
    }

    /// Sets the grid drawn behind the nodes.
    ///
    /// # Arguments
    ///
    /// * `grid` - The grid.
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn grid(mut self, grid: CanvasGrid) -> Self {
        self.set_grid(grid);
        self
    }

    /// Sets whether moved nodes snap to the grid.
    ///
    /// # Arguments
    ///
    /// * `snap` - `true` to snap; it has no effect without a grid.
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn snap(mut self, snap: bool) -> Self {
        self.set_snap(snap);
        self
    }

    /// Sets whether the minimap is shown.
    ///
    /// # Arguments
    ///
    /// * `minimap` - `true` to show it.
    ///
    /// # Returns
    ///
    /// The node graph, for chaining.
    #[must_use]
    pub fn minimap(mut self, minimap: bool) -> Self {
        self.set_minimap(minimap);
        self
    }

    /// Adds a node, on top of the others.  The undo steps are forgotten.
    ///
    /// # Arguments
    ///
    /// * `node` - The node.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if a node already has its number.
    pub fn add_node(&mut self, node: Node) -> bool {
        let added = self.graph.add_node(node);

        if added {
            self.changed_from_code();
        }

        added
    }

    /// Removes a node and every wire that starts or ends at it.  The undo steps are forgotten.
    ///
    /// # Arguments
    ///
    /// * `id` - The node's number.
    ///
    /// # Returns
    ///
    /// `true` if there was such a node.
    pub fn remove_node(&mut self, id: u64) -> bool {
        let removed = self.graph.remove_node(id).is_some();

        if removed {
            self.changed_from_code();
        }

        removed
    }

    /// Adds a wire, if [`NodeGraph::can_connect`] allows it and its input port is free.  The
    /// undo steps are forgotten.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if the wire was added.
    pub fn add_wire(&mut self, wire: Wire) -> bool {
        let added = self.graph.add_wire(wire);

        if added {
            self.changed_from_code();
        }

        added
    }

    /// Removes a wire.  The undo steps are forgotten.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if the wire was there.
    pub fn remove_wire(&mut self, wire: Wire) -> bool {
        let removed = self.graph.remove_wire(wire);

        if removed {
            self.changed_from_code();
        }

        removed
    }

    /// Removes every node and wire, and forgets the undo steps.
    pub fn clear(&mut self) {
        self.graph = Graph::default();
        self.changed_from_code();
    }

    /// Returns the nodes shown.
    ///
    /// # Returns
    ///
    /// The nodes, bottom-most first.
    pub fn nodes(&self) -> &[Node] {
        self.graph.nodes()
    }

    /// Returns the wires shown.
    ///
    /// # Returns
    ///
    /// The wires, in the order they were connected.
    pub fn wires(&self) -> &[Wire] {
        self.graph.wires()
    }

    /// Finds a node.
    ///
    /// # Arguments
    ///
    /// * `id` - The node's number.
    ///
    /// # Returns
    ///
    /// The node, or `None`.
    pub fn node(&self, id: u64) -> Option<&Node> {
        self.graph.node(id)
    }

    /// Returns the top-most node at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in content coordinates (see [`NodeGraph::to_content`]).
    ///
    /// # Returns
    ///
    /// The number of the node whose box holds the point, or `None`.
    pub fn node_at(&self, at: Point) -> Option<u64> {
        self.graph
            .nodes()
            .iter()
            .rev()
            .find(|node| node.bounds().contains(at.x, at.y))
            .map(Node::id)
    }

    /// Tells whether the user could connect a wire: whether it would join an output and an
    /// input that both exist, on two different nodes, whose types have the same name, and is
    /// not already there.  A wire to an input that has another wire can be connected: it takes
    /// the other's place.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if dragging between the two ports would connect them.
    pub fn can_connect(&self, wire: Wire) -> bool {
        self.graph.compatible(wire) && !self.graph.wires().contains(&wire)
    }

    /// Returns the selected nodes.
    ///
    /// # Returns
    ///
    /// Their numbers, in the order they were selected.
    pub fn selection(&self) -> &[u64] {
        &self.selection
    }

    /// Selects nodes, without emitting an event.
    ///
    /// # Arguments
    ///
    /// * `ids` - The numbers of the nodes to select; a number no node has, or a repeated one,
    ///   is left out.
    pub fn set_selection(&mut self, ids: &[u64]) {
        let mut selection = Vec::with_capacity(ids.len());

        for &id in ids {
            if self.graph.node(id).is_some() && !selection.contains(&id) {
                selection.push(id);
            }
        }

        self.cancel_gesture();
        self.selection = selection;
        self.set_invalidated(true);
    }

    /// Undoes the last edit the user made, without posting an event.
    ///
    /// # Returns
    ///
    /// The edits that undid it, in order, for an application that keeps a model of its own;
    /// `None`, and nothing changes, if there is nothing to undo.
    pub fn undo(&mut self) -> Option<Vec<GraphEdit>> {
        let step = self.undone.pop()?;
        let edits: Vec<GraphEdit> = step.iter().rev().map(GraphEdit::inverse).collect();

        self.cancel_gesture();

        for edit in &edits {
            self.graph.apply(edit);
        }

        self.redone.push(step);
        self.prune_selection();
        self.set_invalidated(true);
        Some(edits)
    }

    /// Makes again the last edit undone, without posting an event.
    ///
    /// # Returns
    ///
    /// The edits made, in order; `None`, and nothing changes, if there is nothing to redo.
    pub fn redo(&mut self) -> Option<Vec<GraphEdit>> {
        let step = self.redone.pop()?;

        self.cancel_gesture();

        for edit in &step {
            self.graph.apply(edit);
        }

        self.undone.push(step.clone());
        self.prune_selection();
        self.set_invalidated(true);
        Some(step)
    }

    /// Returns whether there is an edit to undo.
    ///
    /// # Returns
    ///
    /// `true` if [`NodeGraph::undo`] would change the graph.
    pub fn can_undo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Returns whether there is an undone edit to make again.
    ///
    /// # Returns
    ///
    /// `true` if [`NodeGraph::redo`] would change the graph.
    pub fn can_redo(&self) -> bool {
        !self.redone.is_empty()
    }

    /// Returns the size of the content area.
    ///
    /// # Returns
    ///
    /// The size, in content pixels.
    pub fn content_size(&self) -> Size {
        self.content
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
    /// is.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept within the canvas view's limits.
    pub fn set_zoom(&mut self, zoom: f32) {
        let view = self.view();

        self.zoom_at(zoom, point(view.w as i32 / 2, view.h as i32 / 2));
    }

    /// Returns the scroll offset.
    ///
    /// # Returns
    ///
    /// The point of the zoomed content shown at the viewport's upper left-hand corner, in
    /// pixels.
    pub fn offset(&self) -> Point {
        self.clamp_offset(self.offset)
    }

    /// Pans so that a point of the zoomed content is at the viewport's upper left-hand corner,
    /// or as near to it as the content allows.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `offset` - The point, in pixels of zoomed content.
    pub fn scroll_to(&mut self, offset: Point) {
        self.offset = self.clamp_offset(offset);
        self.set_invalidated(true);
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
        let offset = self.offset();
        let along = |at: i32, offset: i32| ((at + offset) as f32 / self.zoom).floor() as i32;

        point(along(at.x, offset.x), along(at.y, offset.y))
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
        let offset = self.offset();

        point(self.scaled(at.x) - offset.x, self.scaled(at.y) - offset.y)
    }

    /// Returns the grid.
    ///
    /// # Returns
    ///
    /// The grid drawn behind the nodes.
    pub fn get_grid(&self) -> CanvasGrid {
        self.grid
    }

    /// Sets the grid drawn behind the nodes.
    ///
    /// # Arguments
    ///
    /// * `grid` - The grid.
    pub fn set_grid(&mut self, grid: CanvasGrid) {
        self.grid = grid;
        self.set_invalidated(true);
    }

    /// Returns whether moved nodes snap to the grid.
    ///
    /// # Returns
    ///
    /// `true` if they do.
    pub fn snaps(&self) -> bool {
        self.snap
    }

    /// Sets whether moved nodes snap to the grid.
    ///
    /// # Arguments
    ///
    /// * `snap` - `true` to snap; it has no effect without a grid.
    pub fn set_snap(&mut self, snap: bool) {
        self.snap = snap;
    }

    /// Returns whether the minimap is shown.
    ///
    /// # Returns
    ///
    /// `true` if it is asked for; a viewport less than twice its size still shows none.
    pub fn has_minimap(&self) -> bool {
        self.minimap
    }

    /// Sets whether the minimap is shown.
    ///
    /// # Arguments
    ///
    /// * `minimap` - `true` to show it.
    pub fn set_minimap(&mut self, minimap: bool) {
        self.minimap = minimap;
        self.set_invalidated(true);
    }

    /// Follows a change made from code: ends what the pointer was doing, forgets the undo
    /// steps, drops selected nodes that are gone, and repaints.
    fn changed_from_code(&mut self) {
        self.gesture = Gesture::Idle;
        self.undone.clear();
        self.redone.clear();
        self.prune_selection();
        self.set_invalidated(true);
    }

    /// Drops from the selection the nodes that are gone.
    fn prune_selection(&mut self) {
        let graph = &self.graph;

        self.selection.retain(|&id| graph.node(id).is_some());
    }

    /// Returns the viewport's size.
    ///
    /// # Returns
    ///
    /// The widget's size inside its border, in pixels.
    fn view(&self) -> Size {
        inner_size(self.get_size())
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
        let (content, view) = (self.scaled_content(), self.view());
        let max = point(
            content.w.saturating_sub(view.w) as i32,
            content.h.saturating_sub(view.h) as i32,
        );

        point(offset.x.clamp(0, max.x), offset.y.clamp(0, max.y))
    }

    /// Returns where a content rectangle is shown.  Its edges are scaled, not its size, so
    /// rectangles that touch still touch.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle, in content coordinates.
    ///
    /// # Returns
    ///
    /// The rectangle in viewport coordinates, at least one pixel in each direction.
    fn view_rect(&self, rect: Rect) -> Rect {
        let offset = self.offset();
        let (x, y) = (self.scaled(rect.x), self.scaled(rect.y));
        let right = self.scaled(rect.x + rect.w as i32);
        let bottom = self.scaled(rect.y + rect.h as i32);

        Rect::new(
            x - offset.x,
            y - offset.y,
            (right - x).max(1) as u32,
            (bottom - y).max(1) as u32,
        )
    }

    /// Returns the part of the content that is visible.
    ///
    /// # Returns
    ///
    /// The rectangle, in content coordinates.
    fn visible_content(&self) -> Rect {
        let view = self.view();
        let start = self.to_content(point(0, 0));
        let end = self.to_content(point(view.w as i32, view.h as i32));

        Rect::new(
            start.x,
            start.y,
            (end.x - start.x).max(0) as u32,
            (end.y - start.y).max(0) as u32,
        )
    }

    /// Sets the zoom factor, keeping the content point under a point of the viewport where it
    /// is, as far as the content's edges allow.
    ///
    /// # Arguments
    ///
    /// * `zoom` - The zoom factor, kept within the canvas view's limits.
    /// * `anchor` - The point to zoom around, in viewport coordinates.
    fn zoom_at(&mut self, zoom: f32, anchor: Point) {
        let zoom = clamp_zoom(zoom);

        if zoom == self.zoom {
            return;
        }

        let offset = self.offset();
        let along = |anchor: i32, offset: i32| {
            let content = (anchor + offset) as f32 / self.zoom;

            (content * zoom).round() as i32 - anchor
        };
        let wanted = point(along(anchor.x, offset.x), along(anchor.y, offset.y));

        self.zoom = zoom;
        self.offset = self.clamp_offset(wanted);
        self.set_invalidated(true);
    }

    /// Returns the side of a port's square on screen.
    ///
    /// # Returns
    ///
    /// The side at the zoom factor, three pixels at least.
    fn port_side(&self) -> u32 {
        ((layout::PORT_SIZE as f32 * self.zoom).round() as u32).max(3)
    }

    /// Returns where the minimap is drawn.
    ///
    /// # Returns
    ///
    /// Its rectangle in viewport coordinates, or `None` if it is off or does not fit.
    fn minimap_rect(&self) -> Option<Rect> {
        if !self.minimap {
            return None;
        }

        layout::minimap_rect(self.view(), self.content, MINIMAP_MOST, MINIMAP_MARGIN)
    }

    /// Pans so that the content point under a point of the minimap is at the middle of the
    /// viewport, as far as the content's edges allow.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in viewport coordinates.
    /// * `map` - The minimap's rectangle.
    fn center_from_map(&mut self, at: Point, map: Rect) {
        let view = self.view();
        let along = |at: i32, start: i32, map: u32, content: u32, view: u32| {
            let part = (at - start) as f32 / map.max(1) as f32;

            (part * content as f32 * self.zoom).round() as i32 - view as i32 / 2
        };

        self.offset = self.clamp_offset(point(
            along(at.x, map.x, map.w, self.content.w, view.w),
            along(at.y, map.y, map.h, self.content.h, view.h),
        ));
        self.set_invalidated(true);
    }

    /// Returns where a port is on screen.
    ///
    /// # Arguments
    ///
    /// * `port` - The port.
    ///
    /// # Returns
    ///
    /// Its center in viewport coordinates, or `None` if there is no such port.
    fn port_center(&self, port: PortRef) -> Option<Point> {
        self.graph
            .node(port.node)
            .and_then(|node| node.port_position(port.side, port.index))
            .map(|at| self.to_view(at))
    }

    /// Finds what is under a point: the top-most node's port or box.  A port is taken a little
    /// way around its square, so it is easy to press.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in viewport coordinates.
    ///
    /// # Returns
    ///
    /// The port, the node, or nothing.
    fn hit(&self, at: Point) -> Hit {
        let reach = (self.port_side() as i32 / 2 + 2).max(layout::PORT_REACH);
        let content = self.to_content(at);

        for node in self.graph.nodes().iter().rev() {
            let bounds = node.bounds();
            let rect = self.view_rect(bounds);
            // Only a node near the point can have a port under it.
            let near = at.x >= rect.x - reach
                && at.x <= rect.x + rect.w as i32 + reach
                && at.y >= rect.y - reach
                && at.y <= rect.y + rect.h as i32 + reach;

            if near {
                for (side, ports) in [
                    (PortSide::Input, node.inputs()),
                    (PortSide::Output, node.outputs()),
                ] {
                    for index in 0..ports.len() {
                        let port = PortRef {
                            node: node.id(),
                            side,
                            index,
                        };

                        if let Some(center) = self.port_center(port)
                            && (at.x - center.x).abs() <= reach
                            && (at.y - center.y).abs() <= reach
                        {
                            return Hit::Port(port);
                        }
                    }
                }
            }

            if bounds.contains(content.x, content.y) {
                return Hit::Node(node.id());
            }
        }

        Hit::Nothing
    }

    /// Tells whether a dragged wire may go to a port.
    ///
    /// # Arguments
    ///
    /// * `fixed` - The port the wire stays on.
    /// * `other` - The port it would go to.
    /// * `detached` - The wire picked up, which may go back where it was.
    ///
    /// # Returns
    ///
    /// The wire the two ports would make, if they are compatible and it is not already there.
    fn wire_between(&self, fixed: PortRef, other: PortRef, detached: Option<Wire>) -> Option<Wire> {
        let wire = match (fixed.side, other.side) {
            (PortSide::Output, PortSide::Input) => {
                Wire::new(fixed.node, fixed.index, other.node, other.index)
            }
            (PortSide::Input, PortSide::Output) => {
                Wire::new(other.node, other.index, fixed.node, fixed.index)
            }
            _ => return None,
        };
        let allowed = self.graph.compatible(wire)
            && (Some(wire) == detached || !self.graph.wires().contains(&wire));

        allowed.then_some(wire)
    }

    /// Returns the port a dragged wire has snapped to.
    ///
    /// # Arguments
    ///
    /// * `fixed` - The port the wire stays on.
    /// * `detached` - The wire picked up.
    /// * `at` - Where the pointer is, in viewport coordinates.
    ///
    /// # Returns
    ///
    /// The port under the pointer, if the wire may go to it.
    fn wire_target(&self, fixed: PortRef, detached: Option<Wire>, at: Point) -> Option<PortRef> {
        match self.hit(at) {
            Hit::Port(port) if self.wire_between(fixed, port, detached).is_some() => Some(port),
            _ => None,
        }
    }

    /// Works out what dropping a dragged wire changes.
    ///
    /// # Arguments
    ///
    /// * `fixed` - The port the wire stays on.
    /// * `detached` - The wire picked up.
    /// * `at` - Where the wire was dropped, in viewport coordinates.
    ///
    /// # Returns
    ///
    /// The edits: a new wire on a compatible port (taking the place of the wire picked up, and
    /// of a wire already at that input); the wire picked up removed on empty space; nothing on
    /// a port the wire may not go to, or where it already was.
    fn wire_edits(&self, fixed: PortRef, detached: Option<Wire>, at: Point) -> Vec<GraphEdit> {
        let Hit::Port(port) = self.hit(at) else {
            return detached.map(GraphEdit::WireRemoved).into_iter().collect();
        };
        let Some(wire) = self.wire_between(fixed, port, detached) else {
            return Vec::new();
        };

        if Some(wire) == detached {
            return Vec::new();
        }

        let taken = self
            .graph
            .wire_into(wire.to, wire.input)
            .filter(|taken| Some(*taken) != detached);

        detached
            .into_iter()
            .chain(taken)
            .map(GraphEdit::WireRemoved)
            .chain([GraphEdit::WireAdded(wire)])
            .collect()
    }

    /// Returns the selected nodes and where they are.
    ///
    /// # Returns
    ///
    /// Each selected node's number and rectangle, in content coordinates.
    fn selected_bounds(&self) -> Vec<(u64, Rect)> {
        self.selection
            .iter()
            .filter_map(|&id| self.graph.node(id).map(|node| (id, node.bounds())))
            .collect()
    }

    /// Shortens a move so the moved nodes stay inside the content.  Nodes that already
    /// overhang an edge of the content are not held back along that axis.
    ///
    /// # Arguments
    ///
    /// * `delta` - The move wanted, in content pixels.
    /// * `origins` - The nodes and where they started.
    ///
    /// # Returns
    ///
    /// The move allowed.
    fn keep_inside(&self, delta: Point, origins: &[(u64, Rect)]) -> Point {
        let Some(left) = origins.iter().map(|(_, r)| r.x).min() else {
            return point(0, 0);
        };
        let top = origins.iter().map(|(_, r)| r.y).min().unwrap_or(0);
        let right = origins.iter().map(|(_, r)| r.x + r.w as i32).max();
        let bottom = origins.iter().map(|(_, r)| r.y + r.h as i32).max();
        let along = |delta: i32, low: i32, high: i32| {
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

    /// Works out how far a drag moves the nodes: the pointer's travel, snapped so the pressed
    /// node lands on the grid (when snapping), and kept inside the content.
    ///
    /// # Arguments
    ///
    /// * `raw` - The pointer's travel since the press, in content pixels.
    /// * `primary` - The node pressed.
    /// * `origins` - The nodes and where they started.
    ///
    /// # Returns
    ///
    /// The move, in content pixels.
    fn drag_delta(&self, raw: Point, primary: u64, origins: &[(u64, Rect)]) -> Point {
        let anchor = origins
            .iter()
            .find(|(id, _)| *id == primary)
            .map(|(_, r)| point(r.x, r.y));
        let snapped = match (anchor, self.grid.spacing()) {
            (Some(anchor), Some(spacing)) if self.snap => point(
                snap_to(anchor.x + raw.x, spacing) - anchor.x,
                snap_to(anchor.y + raw.y, spacing) - anchor.y,
            ),
            _ => raw,
        };

        self.keep_inside(snapped, origins)
    }

    /// Puts nodes at their starting places moved by a distance, without an edit.
    ///
    /// # Arguments
    ///
    /// * `origins` - The nodes and where they started.
    /// * `delta` - How far from there to put them, in content pixels.
    fn place(&mut self, origins: &[(u64, Rect)], delta: Point) {
        for (id, origin) in origins {
            self.graph
                .place(*id, point(origin.x + delta.x, origin.y + delta.y));
        }

        self.set_invalidated(true);
    }

    /// Ends whatever the pointer is doing without finishing it: dragged nodes go back to where
    /// they were, a rubber band's selection is undone, and a dragged wire is dropped.
    fn cancel_gesture(&mut self) {
        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Move { origins, live, .. } => {
                if live {
                    self.place(&origins, point(0, 0));
                }
            }
            Gesture::Band { before, .. } => self.selection = before,
            Gesture::Wire { .. } | Gesture::Pan { .. } | Gesture::Map | Gesture::Idle => {}
        }

        self.set_invalidated(true);
    }

    /// Reports a new selection: emits `SelectionChanged`, and repaints.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits the event.
    fn selection_changed(&mut self, ctx: &mut EventCtx) {
        ctx.emit(Event::SelectionChanged { id: self.get_id() });
        self.set_invalidated(true);
    }

    /// Posts [`GraphEdited`], and `SelectionChanged` if the edits removed selected nodes.
    ///
    /// # Arguments
    ///
    /// * `edits` - The edits, already made.
    /// * `cause` - Whether the user edited, undid, or redid.
    /// * `selected` - The selection before the edits.
    /// * `ctx` - Posts and emits the events.
    fn report(
        &mut self,
        edits: Vec<GraphEdit>,
        cause: EditCause,
        selected: &[u64],
        ctx: &mut EventCtx,
    ) {
        if self.selection != selected {
            self.selection_changed(ctx);
        }

        ctx.post(
            EventTarget::ApplicationOnly,
            GraphEdited {
                id: self.get_id(),
                edits,
                cause,
            },
        );
        self.set_invalidated(true);
    }

    /// Makes the edits of one user action: changes the graph, keeps the edits as one undo
    /// step, forgets what was undone, and reports them.
    ///
    /// # Arguments
    ///
    /// * `edits` - The edits; nothing happens for none.
    /// * `ctx` - Posts [`GraphEdited`].
    fn commit(&mut self, edits: Vec<GraphEdit>, ctx: &mut EventCtx) {
        if edits.is_empty() {
            return;
        }

        let selected = self.selection.clone();

        for edit in &edits {
            self.graph.apply(edit);
        }

        self.undone.push(edits.clone());

        if self.undone.len() > UNDO_LIMIT {
            self.undone.remove(0);
        }

        self.redone.clear();
        self.prune_selection();
        self.report(edits, EditCause::Edit, &selected, ctx);
    }

    /// Undoes or redoes for the keyboard, and reports it.
    ///
    /// # Arguments
    ///
    /// * `cause` - [`EditCause::Undo`] or [`EditCause::Redo`].
    /// * `ctx` - Posts [`GraphEdited`].
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if there was a step to undo or redo.
    fn step_history(&mut self, cause: EditCause, ctx: &mut EventCtx) -> Propagation {
        let selected = self.selection.clone();
        let edits = match cause {
            EditCause::Undo => self.undo(),
            _ => self.redo(),
        };

        match edits {
            Some(edits) => {
                self.report(edits, cause, &selected, ctx);
                Propagation::Stop
            }
            None => Propagation::Continue,
        }
    }

    /// Removes the selected nodes and their wires, as one edit.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Posts [`GraphEdited`] and emits `SelectionChanged`.
    ///
    /// # Returns
    ///
    /// `true` if any node was selected.
    fn delete_selection(&mut self, ctx: &mut EventCtx) -> bool {
        let nodes: Vec<Node> = self
            .graph
            .nodes()
            .iter()
            .filter(|node| self.selection.contains(&node.id()))
            .cloned()
            .collect();

        if nodes.is_empty() {
            return false;
        }

        let ids: Vec<u64> = nodes.iter().map(Node::id).collect();
        let wires = self.graph.wires_of(&ids);

        self.commit(vec![GraphEdit::NodesRemoved { nodes, wires }], ctx);
        true
    }

    /// Copies the selected nodes, and the wires between them, for pasting.  The
    /// copy is the widget's own: it does not go to the system clipboard.
    ///
    /// # Returns
    ///
    /// `true` if any node was selected.
    fn copy(&mut self) -> bool {
        let nodes: Vec<Node> = self
            .graph
            .nodes()
            .iter()
            .filter(|node| self.selection.contains(&node.id()))
            .cloned()
            .collect();

        if nodes.is_empty() {
            return false;
        }

        let ids: Vec<u64> = nodes.iter().map(Node::id).collect();

        self.clipboard = (nodes, self.graph.wires_within(&ids));
        self.pastes = 0;
        true
    }

    /// Adds the copied nodes and their wires as one edit, a little down and to the right of
    /// where they were copied (further for each paste), with numbers no node has, and selects
    /// them.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Posts [`GraphEdited`] and emits `SelectionChanged`.
    ///
    /// # Returns
    ///
    /// `true` if there were copied nodes to paste.
    fn paste(&mut self, ctx: &mut EventCtx) -> bool {
        if self.clipboard.0.is_empty() {
            return false;
        }

        self.pastes += 1;

        let step = PASTE_STEP.saturating_mul(self.pastes);
        let bounds: Vec<(u64, Rect)> = self
            .clipboard
            .0
            .iter()
            .map(|node| (node.id(), node.bounds()))
            .collect();
        let shift = self.keep_inside(point(step, step), &bounds);
        let mut next = self.graph.free_id();
        let mut numbers = HashMap::new();
        let nodes: Vec<Node> = self
            .clipboard
            .0
            .iter()
            .map(|node| {
                let mut copy = node.clone();
                let origin = node.origin();

                numbers.insert(node.id(), next);
                copy.set_id(next);
                copy.set_origin(point(origin.x + shift.x, origin.y + shift.y));
                next = next.saturating_add(1);
                copy
            })
            .collect();
        let wires: Vec<Wire> = self
            .clipboard
            .1
            .iter()
            .filter_map(|wire| {
                let (from, to) = (numbers.get(&wire.from)?, numbers.get(&wire.to)?);

                Some(Wire::new(*from, wire.output, *to, wire.input))
            })
            .collect();
        let pasted: Vec<u64> = nodes.iter().map(Node::id).collect();

        self.commit(vec![GraphEdit::NodesAdded { nodes, wires }], ctx);
        self.set_selection(&pasted);
        self.selection_changed(ctx);
        true
    }

    /// Returns the nodes a rubber band selects: the ones it adds to, then every node it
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
    fn banded(&self, start: Point, end: Point, base: &[u64]) -> Vec<u64> {
        let band = spanning(start, end);
        let mut selection = base.to_vec();

        for node in self.graph.nodes() {
            if node.bounds().intersection(&band).is_some() && !selection.contains(&node.id()) {
                selection.push(node.id());
            }
        }

        selection
    }

    /// Handles a press of the left button on the viewport: pans from the minimap or with Space
    /// held, starts a wire on a port, selects and starts moving a node, or starts a rubber
    /// band on empty space.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in viewport coordinates.
    /// * `window` - Where, in window coordinates.
    /// * `ctx` - Emits `SelectionChanged`, and tells the modifiers held and the drawing mode.
    fn press(&mut self, at: Point, window: Point, ctx: &mut EventCtx) {
        if let Some(map) = self.minimap_rect()
            && map.contains(at.x, at.y)
        {
            self.gesture = Gesture::Map;
            self.center_from_map(at, map);
            return;
        }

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
        let id = match self.hit(at) {
            Hit::Port(port) => {
                // A wired input gives up its wire, which is then dragged from its output.
                let detached = match port.side {
                    PortSide::Input => self.graph.wire_into(port.node, port.index),
                    PortSide::Output => None,
                };
                let fixed = detached.map_or(port, |wire| PortRef {
                    node: wire.from,
                    side: PortSide::Output,
                    index: wire.output,
                });

                self.gesture = Gesture::Wire {
                    fixed,
                    at,
                    detached,
                };
                self.set_invalidated(true);
                return;
            }
            Hit::Nothing => {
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
                self.set_invalidated(true);
                return;
            }
            Hit::Node(id) => id,
        };
        let was_selected = self.selection.contains(&id);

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

        self.graph.raise(id);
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
        self.set_invalidated(true);
    }

    /// Follows the pointer while a button is held: pans, stretches the rubber band, drags the
    /// selected nodes, or drags a wire.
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
        match std::mem::replace(&mut self.gesture, Gesture::Idle) {
            Gesture::Idle => return false,
            Gesture::Pan { button, last } => {
                let offset = self.offset();

                self.offset = self.clamp_offset(point(
                    offset.x - (window.x - last.x),
                    offset.y - (window.y - last.y),
                ));
                self.gesture = Gesture::Pan {
                    button,
                    last: window,
                };
            }
            Gesture::Map => {
                if let Some(map) = self.minimap_rect() {
                    self.center_from_map(at, map);
                }

                self.gesture = Gesture::Map;
            }
            Gesture::Band {
                start,
                base,
                before,
                ..
            } => {
                let end = self.to_content(at);

                self.selection = self.banded(start, end, &base);
                self.gesture = Gesture::Band {
                    start,
                    end,
                    base,
                    before,
                };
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
                let content = self.to_content(at);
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
            }
            Gesture::Wire {
                fixed, detached, ..
            } => {
                self.gesture = Gesture::Wire {
                    fixed,
                    at,
                    detached,
                };
            }
        }

        self.set_invalidated(true);
        true
    }

    /// Finishes what the pointer was doing when its button is released: connects, moves, or
    /// removes a wire, reports a move of the nodes, or reports a new selection.
    ///
    /// # Arguments
    ///
    /// * `button` - The button released.
    /// * `at` - Where it was released, in viewport coordinates.
    /// * `ctx` - Emits `SelectionChanged` and posts [`GraphEdited`].
    ///
    /// # Returns
    ///
    /// `true` if the release ended a gesture.
    fn release(&mut self, button: MouseButton, at: Point, ctx: &mut EventCtx) -> bool {
        let ends = match &self.gesture {
            Gesture::Idle => false,
            Gesture::Pan { button: held, .. } => *held == button,
            _ => button == MouseButton::Left,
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
                collapse,
                ..
            } => {
                if dragging {
                    // The edit moves the nodes from where they started, live drag or not.
                    self.place(&origins, point(0, 0));

                    if delta != point(0, 0) {
                        let nodes = origins.iter().map(|(id, _)| *id).collect();

                        self.commit(vec![GraphEdit::NodesMoved { nodes, delta }], ctx);
                    }
                } else if collapse {
                    self.selection = vec![primary];
                    self.selection_changed(ctx);
                }
            }
            Gesture::Wire {
                fixed, detached, ..
            } => {
                let edits = self.wire_edits(fixed, detached, at);

                self.commit(edits, ctx);
            }
            Gesture::Pan { .. } | Gesture::Map | Gesture::Idle => {}
        }

        self.set_invalidated(true);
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
    /// end of the content, so a container around the graph can scroll.
    fn wheel(&mut self, precise: (f32, f32), ctx: &EventCtx) -> Propagation {
        let modifiers = ctx.modifiers();

        if modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) {
            let view = self.view();
            let anchor = self
                .pointer
                .unwrap_or(point(view.w as i32 / 2, view.h as i32 / 2));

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

        let offset = self.offset();
        let target = self.clamp_offset(point(offset.x + dx, offset.y + dy));

        if target == offset {
            return Propagation::Continue;
        }

        self.scroll_to(target);
        Propagation::Stop
    }

    /// Handles a key while the graph has the focus: editing, undo and redo, nudging, selecting
    /// everything, arming the pan, and cancelling a drag.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `ctx` - Posts [`GraphEdited`] and emits `SelectionChanged`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a key the graph used.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let idle = self.gesture == Gesture::Idle;
        let stop_if = |used: bool| {
            if used {
                Propagation::Stop
            } else {
                Propagation::Continue
            }
        };
        let step = match self.grid.spacing() {
            Some(spacing) if self.snap => spacing as i32,
            _ => 1,
        };
        let nudge = match key {
            Key::Escape if !idle => {
                self.cancel_gesture();
                return Propagation::Stop;
            }
            Key::Char(' ') if !command => {
                self.space = true;
                return Propagation::Stop;
            }
            // Nothing else is edited while the pointer is dragging something.
            _ if !idle => return Propagation::Continue,
            Key::Left if !command => point(-step, 0),
            Key::Right if !command => point(step, 0),
            Key::Up if !command => point(0, -step),
            Key::Down if !command => point(0, step),
            Key::Delete | Key::Backspace => return stop_if(self.delete_selection(ctx)),
            Key::Char('a') if command => {
                let all: Vec<u64> = self.graph.nodes().iter().map(Node::id).collect();

                if self.selection != all {
                    self.selection = all;
                    self.selection_changed(ctx);
                }

                return Propagation::Stop;
            }
            Key::Char('c') if command => return stop_if(self.copy()),
            Key::Char('x') if command => {
                return stop_if(self.copy() && self.delete_selection(ctx));
            }
            Key::Char('v') if command => return stop_if(self.paste(ctx)),
            Key::Char('z') if command && shift => return self.step_history(EditCause::Redo, ctx),
            Key::Char('z') if command => return self.step_history(EditCause::Undo, ctx),
            Key::Char('y') if command => return self.step_history(EditCause::Redo, ctx),
            _ => return Propagation::Continue,
        };
        let origins = self.selected_bounds();
        let delta = self.keep_inside(nudge, &origins);

        if origins.is_empty() || delta == point(0, 0) {
            return stop_if(!origins.is_empty());
        }

        let nodes = origins.iter().map(|(id, _)| *id).collect();

        self.commit(vec![GraphEdit::NodesMoved { nodes, delta }], ctx);
        Propagation::Stop
    }

    /// Draws one wire, if any of it is in the viewport.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    /// * `from` - Where the wire starts (an output), in viewport coordinates.
    /// * `to` - Where it ends (an input), in viewport coordinates.
    /// * `viewport` - The viewport, in its own coordinates.
    fn paint_wire(&self, p: &mut dyn Painter, from: Point, to: Point, viewport: Rect) {
        if layout::wire_bounds(from, to, self.zoom)
            .intersection(&viewport)
            .is_none()
        {
            return;
        }

        let border = BORDER as i32;

        for pair in layout::wire_path(from, to, self.zoom).windows(2) {
            p.line(
                point(pair[0].x + border, pair[0].y + border),
                point(pair[1].x + border, pair[1].y + border),
                INK,
            );
        }
    }

    /// Draws the wires that cross the viewport, except one being dragged.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    /// * `viewport` - The viewport, in its own coordinates.
    fn paint_wires(&self, p: &mut dyn Painter, viewport: Rect) {
        let nodes: HashMap<u64, &Node> = self
            .graph
            .nodes()
            .iter()
            .map(|node| (node.id(), node))
            .collect();
        let hidden = match &self.gesture {
            Gesture::Wire { detached, .. } => *detached,
            _ => None,
        };

        for wire in self.graph.wires() {
            if Some(*wire) == hidden {
                continue;
            }

            let from = nodes
                .get(&wire.from)
                .and_then(|node| node.port_position(PortSide::Output, wire.output));
            let to = nodes
                .get(&wire.to)
                .and_then(|node| node.port_position(PortSide::Input, wire.input));

            if let (Some(from), Some(to)) = (from, to) {
                self.paint_wire(p, self.to_view(from), self.to_view(to), viewport);
            }
        }
    }

    /// Works out what the nodes need to know to draw their ports.
    ///
    /// # Arguments
    ///
    /// * `text` - The text styles, when text is large enough to draw.
    ///
    /// # Returns
    ///
    /// The wired ports and, while a wire is dragged, the ports it may go to and the one it has
    /// snapped to.
    fn shown<'a>(&self, text: Option<&'a Lettering>) -> Shown<'a> {
        let dragged = match &self.gesture {
            Gesture::Wire {
                fixed,
                at,
                detached,
            } => Some((*fixed, *at, *detached)),
            _ => None,
        };
        let hidden = dragged.and_then(|(_, _, detached)| detached);
        let mut wired = HashSet::new();

        for wire in self.graph.wires().iter().filter(|w| Some(**w) != hidden) {
            wired.insert(PortRef {
                node: wire.from,
                side: PortSide::Output,
                index: wire.output,
            });
            wired.insert(PortRef {
                node: wire.to,
                side: PortSide::Input,
                index: wire.input,
            });
        }

        let wiring = dragged.map(|(fixed, _, detached)| {
            // Only ports on the other side of other nodes can take the wire.
            let side = match fixed.side {
                PortSide::Input => PortSide::Output,
                PortSide::Output => PortSide::Input,
            };
            let mut open = HashSet::new();

            for node in self.graph.nodes() {
                let count = match side {
                    PortSide::Input => node.inputs().len(),
                    PortSide::Output => node.outputs().len(),
                };

                for index in 0..count {
                    let port = PortRef {
                        node: node.id(),
                        side,
                        index,
                    };

                    if self.wire_between(fixed, port, detached).is_some() {
                        open.insert(port);
                    }
                }
            }

            (fixed, open)
        });
        let target =
            dragged.and_then(|(fixed, at, detached)| self.wire_target(fixed, detached, at));

        Shown {
            wired,
            wiring,
            target,
            text,
        }
    }

    /// Draws the nodes that are in the viewport, bottom-most first.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    /// * `viewport` - The viewport, in its own coordinates.
    /// * `shown` - What the nodes need to know to draw their ports and text.
    fn paint_nodes(&self, p: &mut dyn Painter, viewport: Rect, shown: &Shown<'_>) {
        let reach = self.port_side();

        for node in self.graph.nodes() {
            let rect = self.view_rect(node.bounds());
            // The ports stick out of the node's sides.
            let grown = Rect::new(rect.x - reach as i32, rect.y, rect.w + 2 * reach, rect.h);

            if grown.intersection(&viewport).is_some() {
                self.paint_node(p, node, rect, shown);
            }
        }
    }

    /// Draws one node: a white box with a one-pixel border, a gray title bar (inverted when the
    /// node is selected), and a square for each port with its name beside it.  A port with a
    /// wire is filled; while a wire is dragged, a port it may not go to is dithered.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    /// * `node` - The node.
    /// * `rect` - Where its box is, in viewport coordinates.
    /// * `shown` - What the node needs to know to draw its ports and text.
    fn paint_node(&self, p: &mut dyn Painter, node: &Node, rect: Rect, shown: &Shown<'_>) {
        let border = BORDER as i32;
        let frame = Rect::new(rect.x + border, rect.y + border, rect.w, rect.h);
        let selected = self.selection.contains(&node.id());
        let top = node.origin().y;
        let title = ((self.scaled(top + layout::TITLE_HEIGHT as i32) - self.scaled(top)).max(1)
            as u32)
            .min(frame.h);
        let (bar, ink) = if selected {
            (INK, Color::WHITE)
        } else {
            (TITLE_FILL, INK)
        };
        let pad = (TEXT_PAD * self.zoom).round() as u32;
        let side = self.port_side();

        p.fill_rect(frame, Color::WHITE);
        p.fill_rect(Rect::new(frame.x, frame.y, frame.w, title), bar);
        p.fill_rect(
            Rect::new(frame.x, frame.y + title as i32 - 1, frame.w, 1),
            INK,
        );
        paint::border_rect(p, frame, INK, 1);

        if let Some(text) = shown.text
            && frame.w > 2 * pad
        {
            let line = text.line.min(title);

            paint::text(
                p,
                Rect::new(
                    frame.x + pad as i32,
                    frame.y + ((title - line) / 2) as i32,
                    frame.w - 2 * pad,
                    line,
                ),
                &text.center,
                ink,
                node.title(),
                Truncate::End,
            );
        }

        for (port_side, ports, others) in [
            (PortSide::Input, node.inputs(), node.outputs().len()),
            (PortSide::Output, node.outputs(), node.inputs().len()),
        ] {
            for (index, port) in ports.iter().enumerate() {
                let port_ref = PortRef {
                    node: node.id(),
                    side: port_side,
                    index,
                };
                let Some(center) = self.port_center(port_ref) else {
                    continue;
                };
                let square = Rect::new(
                    center.x - side as i32 / 2 + border,
                    center.y - side as i32 / 2 + border,
                    side,
                    side,
                );
                let fixed = shown.wiring.as_ref().map(|(fixed, _)| *fixed);
                let filled = shown.wired.contains(&port_ref)
                    || shown.target == Some(port_ref)
                    || fixed == Some(port_ref);

                if filled {
                    p.fill_rect(square, INK);
                } else {
                    p.fill_rect(square, Color::WHITE);
                    paint::border_rect(p, square, INK, 1);
                }

                if let Some((fixed, open)) = &shown.wiring
                    && *fixed != port_ref
                    && !open.contains(&port_ref)
                {
                    p.dither_overlay(square, Color::WHITE);
                }

                let Some(text) = shown.text else {
                    continue;
                };
                // A name has the whole row when the other side has no port beside it.
                let gap = side / 2 + pad;
                let row = if index < others {
                    frame.w / 2
                } else {
                    frame.w.saturating_sub(gap)
                };
                let room = row.saturating_sub(gap);

                if room == 0 {
                    continue;
                }

                let (x, style) = match port_side {
                    PortSide::Input => (frame.x + gap as i32, &text.leading),
                    PortSide::Output => (
                        frame.x + frame.w as i32 - gap as i32 - room as i32,
                        &text.trailing,
                    ),
                };

                paint::text(
                    p,
                    Rect::new(
                        x,
                        center.y + border - (text.line / 2) as i32,
                        room,
                        text.line,
                    ),
                    style,
                    INK,
                    port.name(),
                    Truncate::End,
                );
            }
        }
    }

    /// Draws what the pointer is dragging: the rubber band, the outlines of nodes moved in
    /// outline mode, or a wire, which ends at the pointer or at the port it has snapped to.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    /// * `viewport` - The viewport, in its own coordinates.
    /// * `target` - The port a dragged wire has snapped to.
    fn paint_gesture(&self, p: &mut dyn Painter, viewport: Rect, target: Option<PortRef>) {
        let border = BORDER as i32;
        let on_surface = |rect: Rect| Rect::new(rect.x + border, rect.y + border, rect.w, rect.h);

        match &self.gesture {
            Gesture::Band { start, end, .. } => {
                dotted_rect(p, on_surface(self.view_rect(spanning(*start, *end))));
            }
            Gesture::Move {
                origins,
                delta,
                dragging: true,
                live: false,
                ..
            } => {
                for (_, origin) in origins {
                    let moved =
                        Rect::new(origin.x + delta.x, origin.y + delta.y, origin.w, origin.h);

                    dotted_rect(p, on_surface(self.view_rect(moved)));
                }
            }
            Gesture::Wire { fixed, at, .. } => {
                let Some(start) = self.port_center(*fixed) else {
                    return;
                };
                let end = target
                    .and_then(|port| self.port_center(port))
                    .unwrap_or(*at);
                let (from, to) = match fixed.side {
                    PortSide::Output => (start, end),
                    PortSide::Input => (end, start),
                };

                self.paint_wire(p, from, to, viewport);
            }
            _ => {}
        }
    }

    /// Draws the minimap: the whole content in a small bordered box, each node a gray mark
    /// (black when selected), and the part in view outlined.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, clipped to the viewport.
    fn paint_minimap(&self, p: &mut dyn Painter) {
        let Some(map) = self.minimap_rect() else {
            return;
        };
        let border = BORDER as i32;
        let view = self.view();
        let frame = Rect::new(map.x + border, map.y + border, map.w, map.h);
        let (across, down) = (
            map.w as f32 / self.content.w.max(1) as f32,
            map.h as f32 / self.content.h.max(1) as f32,
        );
        let mark = |rect: Rect| {
            Rect::new(
                frame.x + (rect.x as f32 * across).round() as i32,
                frame.y + (rect.y as f32 * down).round() as i32,
                ((rect.w as f32 * across).round() as u32).max(1),
                ((rect.h as f32 * down).round() as u32).max(1),
            )
        };

        p.fill_rect(frame, BACKGROUND);
        p.clip(Some(frame));

        for node in self.graph.nodes() {
            let color = if self.selection.contains(&node.id()) {
                INK
            } else {
                MAP_NODE
            };

            p.fill_rect(mark(node.bounds()), color);
        }

        paint::border_rect(p, mark(self.visible_content()), INK, 1);
        p.clip(Some(Rect::new(border, border, view.w, view.h)));
        paint::border_rect(p, frame, INK, 1);
    }
}

impl Widget for NodeGraph {
    /// Returns the node graph's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the node graph's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// The node graph does not invert while pressed, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Describes the node graph to a screen reader: a group whose value counts its nodes, its
    /// wires, and the selected nodes.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_value(format!(
                "{} nodes, {} wires, {} selected",
                self.graph.nodes().len(),
                self.graph.wires().len(),
                self.selection.len()
            ))
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the background, the visible part of the grid, the wires and the nodes that are in
    /// the viewport, what the pointer is dragging, the minimap, and the one-pixel border.
    /// Text smaller than six points at the zoom factor is left out.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the node graph.
    fn paint(&self, p: &mut dyn Painter) {
        let border = BORDER as i32;
        let view = self.view();
        let viewport = Rect::new(0, 0, view.w, view.h);
        let points = (TEXT_SIZE * self.zoom).round();
        let lettering = (points >= MIN_TEXT_SIZE).then(|| {
            let font = Font::default().with_size(points.min(512.0) as u16);
            let style = |justify| TextStyle::new(font.clone(), INK, justify);
            let center = style(TextJustify::Center);

            Lettering {
                line: p.line_height(&center),
                center,
                leading: style(TextJustify::Leading),
                trailing: style(TextJustify::Trailing),
            }
        });
        let shown = self.shown(lettering.as_ref());

        paint::fill(p, self.get_color());
        p.clip(Some(Rect::new(border, border, view.w, view.h)));
        paint_grid(
            p,
            self.grid,
            self.zoom,
            self.offset(),
            view,
            self.scaled_content(),
        );
        self.paint_wires(p, viewport);
        self.paint_nodes(p, viewport, &shown);
        self.paint_gesture(p, viewport, shown.target);
        self.paint_minimap(p);
        p.clip(None);
        paint::border(p, self.get_size(), INK, BORDER as u8);
    }

    /// Wires, selects, moves, and rubber-bands with the left button; pans with the middle
    /// button, the left button while Space is held, or the minimap; scrolls and zooms with the
    /// wheel; and edits, undoes, and nudges from the keyboard.  Posts [`ViewChanged`] when the
    /// event zoomed or panned the view.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits and posts the node graph's events, and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the node graph handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let border = BORDER as i32;
        let local = |at: Point| point(at.x - origin.x - border, at.y - origin.y - border);
        let view = self.view();
        let inside = |at: Point| Rect::new(0, 0, view.w, view.h).contains(at.x, at.y);
        let before = (self.zoom, self.offset());
        let result = match event {
            Event::PointerPressed {
                button, position, ..
            } if inside(local(*position)) => {
                if self.gesture != Gesture::Idle {
                    return Propagation::Stop;
                }

                match button {
                    MouseButton::Left => self.press(local(*position), *position, ctx),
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
            Event::PointerMoved { position, .. } => {
                let at = local(*position);

                self.pointer = inside(at).then_some(at);

                if self.drag(at, *position) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::PointerReleased {
                button, position, ..
            } => {
                if self.release(*button, local(*position), ctx) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::Scrolled { precise, .. } => self.wheel((precise.x, precise.y), ctx),
            Event::KeyPressed { key, modifiers, .. } => self.key(*key, *modifiers, ctx),
            Event::KeyReleased {
                key: Key::Char(' '),
                ..
            } => {
                self.space = false;
                Propagation::Stop
            }
            Event::FocusGained { .. } | Event::FocusLost { .. } => {
                self.space = false;
                self.set_invalidated(true);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        };
        let after = (self.zoom, self.offset());

        if after != before {
            ctx.post(
                EventTarget::ApplicationOnly,
                ViewChanged {
                    id: self.get_id(),
                    zoom: after.0,
                    offset: after.1,
                },
            );
        }

        result
    }
}

/// Callbacks for node graph events, registered by node graph ID.
///
/// For the selection, use the core `Engine::on_selection_change(graph, ..)` and read
/// [`NodeGraph::selection`] in it; for the view, use
/// [`CanvasViewCallbacks::on_view_change`](crate::canvas_view::CanvasViewCallbacks::on_view_change).
pub trait NodeGraphCallbacks<S> {
    /// Registers a callback that runs each time the user edited the graph, or undid or redid
    /// an edit.  The widget already shows the change.
    ///
    /// # Arguments
    ///
    /// * `id` - The node graph.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the node graph's ID,
    ///   and the event: the edits, in order, and why they were made.
    fn on_graph_edit<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &GraphEdited) + 'static;
}

impl<S: 'static> NodeGraphCallbacks<S> for Engine<S> {
    /// See [`NodeGraphCallbacks::on_graph_edit`].
    ///
    /// # Arguments
    ///
    /// * `id` - The node graph.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the node graph's ID,
    ///   and the event.
    fn on_graph_edit<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &GraphEdited) + 'static,
    {
        self.on_custom::<GraphEdited, _>(move |state, ui, _source, edited| {
            if edited.id == id {
                callback(state, ui, id, edited);
            }
        });
    }
}
