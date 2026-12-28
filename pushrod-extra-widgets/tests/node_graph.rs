// Node Graph Tests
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

//! Tests that drive a node graph through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn, and the queued events reach the
//! callbacks.

use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::canvas_view::{CanvasGrid, CanvasViewCallbacks};
use pushrod_extra_widgets::node_graph::{
    EditCause, GraphEdit, Node, NodeGraph, NodeGraphCallbacks, PortSide, Wire,
};

/// The window position of the viewport's upper left-hand corner: the graph is at (10, 10) and
/// has a one-pixel border.
const VIEW: i32 = 11;

/// The mockup's nodes, by number.
const NUMBER: u64 = 1;
const TEXT: u64 = 2;
const ADD: u64 = 3;
const FORMAT: u64 = 4;
const PRINT: u64 = 5;

/// Where the mockup's ports are in the viewport, at a zoom of 1 with nothing scrolled.
const NUMBER_OUT: (i32, i32) = (180, 72);
const TEXT_OUT: (i32, i32) = (180, 172);
const ADD_A: (i32, i32) = (240, 72);
const ADD_B: (i32, i32) = (240, 92);
const ADD_SUM: (i32, i32) = (380, 72);
const FORMAT_VALUE: (i32, i32) = (240, 192);
const FORMAT_LABEL: (i32, i32) = (240, 212);
const PRINT_TEXT: (i32, i32) = (440, 132);

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per `SelectionChanged` (`"selection"`) and `ViewChanged`
    /// (`"view <zoom> <x>,<y>"`).
    events: Vec<String>,
    /// Each `GraphEdited`: why, and the edits.
    edits: Vec<(EditCause, Vec<GraphEdit>)>,
}

/// A 640 by 480 window with a node graph at (10, 10): a 600 by 400 viewport onto 2000 by 1500
/// of content, holding the mockup's graph.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    graph: WidgetId,
}

/// The mockup's graph: a number and a text, added and formatted, then printed.
fn mockup() -> NodeGraph {
    let mut graph = NodeGraph::new(size(2000, 1500)).at(10, 10).size(602, 402);

    graph.add_node(
        Node::new(NUMBER, "Number")
            .at(40, 40)
            .output("Value", "number"),
    );
    graph.add_node(Node::new(TEXT, "Text").at(40, 140).output("Value", "text"));
    graph.add_node(
        Node::new(ADD, "Add")
            .at(240, 40)
            .input("A", "number")
            .input("B", "number")
            .output("Sum", "number"),
    );
    graph.add_node(
        Node::new(FORMAT, "Format")
            .at(240, 160)
            .input("Value", "number")
            .input("Label", "text")
            .output("Text", "text"),
    );
    graph.add_node(Node::new(PRINT, "Print").at(440, 100).input("Text", "text"));

    for wire in wires() {
        assert!(graph.add_wire(wire));
    }

    graph
}

/// The mockup's wires.
fn wires() -> Vec<Wire> {
    vec![
        Wire::new(NUMBER, 0, ADD, 0),
        Wire::new(ADD, 0, FORMAT, 0),
        Wire::new(TEXT, 0, FORMAT, 1),
        Wire::new(FORMAT, 0, PRINT, 0),
    ]
}

impl Fixture {
    /// Builds the window around a node graph.
    ///
    /// # Arguments
    ///
    /// * `graph` - The node graph, placed at (10, 10).
    fn around(graph: NodeGraph) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(640, 480), 30);
        let graph = engine.add_widget(graph);

        engine.on_selection_change(graph, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });
        engine.on_graph_edit(graph, |log: &mut Log, _ui, _id, edited| {
            log.edits.push((edited.cause, edited.edits.clone()));
        });
        engine.on_view_change(graph, |log: &mut Log, _ui, _id, zoom, offset| {
            log.events
                .push(format!("view {zoom} {},{}", offset.x, offset.y));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 480)),
            log: Log::default(),
            graph,
        };

        fixture.frame();
        fixture
    }

    /// Builds the window around the mockup's graph.
    fn new() -> Self {
        Self::around(mockup())
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer to a point of the viewport.
    fn move_to(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(VIEW + x, VIEW + y),
        });
    }

    /// Presses a button at a point of the viewport.
    fn press_with(&mut self, button: MouseButton, at: (i32, i32)) {
        self.move_to(at);
        self.send(InputEvent::MouseDown {
            position: point(VIEW + at.0, VIEW + at.1),
            button,
            clicks: 1,
        });
    }

    /// Releases a button at a point of the viewport.
    fn release_with(&mut self, button: MouseButton, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseUp {
            position: point(VIEW + x, VIEW + y),
            button,
            clicks: 1,
        });
    }

    /// Presses the left button at a point of the viewport.
    fn press(&mut self, at: (i32, i32)) {
        self.press_with(MouseButton::Left, at);
    }

    /// Releases the left button at a point of the viewport.
    fn release(&mut self, at: (i32, i32)) {
        self.release_with(MouseButton::Left, at);
    }

    /// Clicks a point of the viewport.
    fn click(&mut self, at: (i32, i32)) {
        self.press(at);
        self.release(at);
    }

    /// Presses the left button, moves the pointer, and releases it.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.press(from);
        self.move_to(to);
        self.release(to);
    }

    /// Holds or lets go of the modifier keys.
    fn hold(&mut self, modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Presses a key with modifier keys held.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Presses a key with Ctrl held.
    fn ctrl(&mut self, key: char) {
        self.key_with(Key::Char(key), Modifiers::CTRL);
    }

    /// Turns the wheel by whole notches.
    fn wheel(&mut self, x: i32, y: i32) {
        self.send(InputEvent::wheel(point(x, y)));
    }

    /// Returns the node graph.
    fn graph(&mut self) -> &NodeGraph {
        let id = self.graph;

        self.engine.widgets().get_as::<NodeGraph>(id).unwrap()
    }

    /// Changes the node graph, then runs a frame.
    fn change(&mut self, change: impl FnOnce(&mut NodeGraph)) {
        let id = self.graph;

        change(self.engine.widgets().get_as_mut::<NodeGraph>(id).unwrap());
        self.frame();
    }

    /// Returns where a node is, in content coordinates.
    fn origin(&mut self, node: u64) -> Point {
        self.graph().node(node).unwrap().origin()
    }

    /// Returns the wires shown, in a fixed order.
    fn sorted_wires(&mut self) -> Vec<Wire> {
        let mut wires = self.graph().wires().to_vec();

        wires.sort_by_key(|wire| (wire.from, wire.output, wire.to, wire.input));
        wires
    }

    /// Returns the nodes shown, in the order of their numbers.
    fn sorted_nodes(&mut self) -> Vec<Node> {
        let mut nodes = self.graph().nodes().to_vec();

        nodes.sort_by_key(Node::id);
        nodes
    }

    /// Returns the calls the node graph's latest paint made.
    fn last_paint(&self) -> Vec<PaintCall> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(widget, _)| *widget == self.graph)
            .map(|(_, calls)| calls.clone())
            .unwrap_or_default()
    }
}

/// The wires of a list in a fixed order.
fn sorted(mut wires: Vec<Wire>) -> Vec<Wire> {
    wires.sort_by_key(|wire| (wire.from, wire.output, wire.to, wire.input));
    wires
}

/// The square a port is drawn in, given its center in the viewport: nine pixels, on the
/// surface (one pixel in from the viewport, for the border).
fn port_square((x, y): (i32, i32)) -> Rect {
    rect(x - 4 + 1, y - 4 + 1, 9, 9)
}

/// Counts the text and line calls of a paint.
fn text_and_lines(calls: &[PaintCall]) -> (usize, usize) {
    (
        calls
            .iter()
            .filter(|call| matches!(call, PaintCall::Text(..)))
            .count(),
        calls
            .iter()
            .filter(|call| matches!(call, PaintCall::Line(..)))
            .count(),
    )
}

#[test]
fn dragging_from_an_output_to_a_compatible_input_connects_them() {
    let mut f = Fixture::new();

    f.drag(NUMBER_OUT, ADD_B);

    assert!(f.graph().wires().contains(&Wire::new(NUMBER, 0, ADD, 1)));
    assert_eq!(
        f.log.edits,
        vec![(
            EditCause::Edit,
            vec![GraphEdit::WireAdded(Wire::new(NUMBER, 0, ADD, 1))]
        )]
    );
}

#[test]
fn dragging_from_an_input_to_a_compatible_output_connects_them_too() {
    let mut f = Fixture::new();

    f.drag(ADD_B, NUMBER_OUT);

    assert!(f.graph().wires().contains(&Wire::new(NUMBER, 0, ADD, 1)));
    assert_eq!(f.log.edits.len(), 1);
}

#[test]
fn wires_connect_only_compatible_ports() {
    let mut f = Fixture::new();

    // Text into a number port, and a number into a text port.
    f.drag(TEXT_OUT, ADD_B);
    f.drag(NUMBER_OUT, PRINT_TEXT);
    // An output to an output, and an input to an input.
    f.drag(NUMBER_OUT, ADD_SUM);
    f.drag(ADD_B, FORMAT_LABEL);
    // A node to itself.
    f.drag(ADD_SUM, ADD_B);
    // A wire that is already there.
    f.drag(NUMBER_OUT, ADD_A);
    // A port to empty space.
    f.drag(NUMBER_OUT, (120, 300));

    assert_eq!(f.sorted_wires(), sorted(wires()));
    assert!(f.log.edits.is_empty(), "nothing was edited");
    assert!(!f.graph().can_undo());

    let graph = f.graph();

    assert!(graph.can_connect(Wire::new(NUMBER, 0, ADD, 1)));
    assert!(!graph.can_connect(Wire::new(TEXT, 0, ADD, 1)), "text");
    assert!(!graph.can_connect(Wire::new(ADD, 0, ADD, 1)), "itself");
    assert!(!graph.can_connect(Wire::new(NUMBER, 0, ADD, 0)), "there");
    assert!(!graph.can_connect(Wire::new(NUMBER, 0, ADD, 7)), "no port");
}

#[test]
fn a_wire_dropped_on_a_wired_input_takes_the_other_wire_s_place() {
    let mut f = Fixture::new();

    f.drag(NUMBER_OUT, FORMAT_VALUE);

    assert_eq!(
        f.log.edits,
        vec![(
            EditCause::Edit,
            vec![
                GraphEdit::WireRemoved(Wire::new(ADD, 0, FORMAT, 0)),
                GraphEdit::WireAdded(Wire::new(NUMBER, 0, FORMAT, 0)),
            ]
        )]
    );
    assert!(!f.graph().wires().contains(&Wire::new(ADD, 0, FORMAT, 0)));

    // Both changes are one step.
    f.ctrl('z');

    assert_eq!(f.sorted_wires(), sorted(wires()));
}

#[test]
fn dragging_from_a_wired_input_picks_its_wire_up() {
    let mut f = Fixture::new();

    // Dropped on another input it may go to, the wire moves there.
    f.drag(ADD_A, ADD_B);

    assert_eq!(
        f.log.edits,
        vec![(
            EditCause::Edit,
            vec![
                GraphEdit::WireRemoved(Wire::new(NUMBER, 0, ADD, 0)),
                GraphEdit::WireAdded(Wire::new(NUMBER, 0, ADD, 1)),
            ]
        )]
    );

    // Dropped where it was, or on a port it may not go to, it stays.
    f.drag(ADD_B, ADD_B);
    f.drag(ADD_B, PRINT_TEXT);

    assert_eq!(f.log.edits.len(), 1);
    assert!(f.graph().wires().contains(&Wire::new(NUMBER, 0, ADD, 1)));

    // Dropped on empty space, it is removed.
    f.drag(PRINT_TEXT, (500, 300));

    assert_eq!(
        f.log.edits[1],
        (
            EditCause::Edit,
            vec![GraphEdit::WireRemoved(Wire::new(FORMAT, 0, PRINT, 0))]
        )
    );
    assert!(!f.graph().wires().contains(&Wire::new(FORMAT, 0, PRINT, 0)));
}

#[test]
fn a_dragged_wire_dithers_the_ports_it_cannot_go_to_and_snaps_to_one_it_can() {
    let mut f = Fixture::new();

    f.press(NUMBER_OUT);
    // Near the Add node's free input, not on it.
    f.move_to((ADD_B.0 + 3, ADD_B.1 + 2));

    let calls = f.last_paint();
    let dithered =
        |at: (i32, i32)| calls.contains(&PaintCall::DitherOverlay(port_square(at), Color::WHITE));

    assert!(dithered(PRINT_TEXT), "a text input");
    assert!(dithered(FORMAT_LABEL), "another text input");
    assert!(dithered(ADD_A), "the input the wire is already at");
    assert!(dithered(TEXT_OUT), "an output");
    assert!(!dithered(ADD_B), "a free number input");
    assert!(!dithered(FORMAT_VALUE), "a number input with another wire");
    assert!(!dithered(NUMBER_OUT), "the port the wire comes from");
    // The port the wire has snapped to is filled, and the wire ends at its center.
    assert!(calls.contains(&PaintCall::FillRect(port_square(ADD_B), Color::BLACK)));

    let last_line = calls
        .iter()
        .rev()
        .find_map(|call| match call {
            PaintCall::Line(_, to, _) => Some(*to),
            _ => None,
        })
        .unwrap();

    assert_eq!(last_line, point(ADD_B.0 + 1, ADD_B.1 + 1));

    // Escape drops the wire.
    f.key(Key::Escape);
    f.release(ADD_B);

    assert!(f.log.edits.is_empty());
    assert_eq!(f.sorted_wires(), sorted(wires()));
    assert!(
        !f.last_paint()
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(..)))
    );
}

#[test]
fn wires_are_drawn_as_curves_between_their_ports() {
    let f = Fixture::new();
    let calls = f.last_paint();
    let lines: Vec<(Point, Point)> = calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Line(from, to, _) => Some((*from, *to)),
            _ => None,
        })
        .collect();
    let on_surface = |(x, y): (i32, i32)| point(x + 1, y + 1);

    // Each wire is many short pieces, from its output to its input.
    assert!(lines.len() >= 4 * 8);

    for (from, to) in [
        (NUMBER_OUT, ADD_A),
        (ADD_SUM, FORMAT_VALUE),
        (TEXT_OUT, FORMAT_LABEL),
    ] {
        assert!(lines.iter().any(|line| line.0 == on_surface(from)));
        assert!(lines.iter().any(|line| line.1 == on_surface(to)));
    }

    // A wired port is filled; a free one is an outline.
    assert!(calls.contains(&PaintCall::FillRect(port_square(ADD_A), Color::BLACK)));
    assert!(calls.contains(&PaintCall::FillRect(port_square(ADD_B), Color::WHITE)));
    assert!(calls.contains(&PaintCall::Rect(port_square(ADD_B), Color::BLACK)));
}

#[test]
fn editing_undoes_and_redoes() {
    let mut f = Fixture::new();
    let (nodes, start) = (f.sorted_nodes(), f.sorted_wires());

    // Three edits: move Print, connect Number to Add's second input, delete Format.
    f.drag((500, 110), (540, 130));
    f.drag(NUMBER_OUT, ADD_B);
    f.click((300, 170));
    f.key(Key::Delete);

    let (edited_nodes, edited_wires) = (f.sorted_nodes(), f.sorted_wires());

    assert_eq!(f.origin(PRINT), point(480, 120));
    assert!(f.graph().node(FORMAT).is_none());
    assert_eq!(
        edited_wires,
        vec![Wire::new(NUMBER, 0, ADD, 0), Wire::new(NUMBER, 0, ADD, 1)]
    );
    assert_eq!(f.log.edits.len(), 3);

    // Undo takes them back one at a time, last first.
    f.ctrl('z');

    assert!(f.graph().node(FORMAT).is_some());
    assert_eq!(f.sorted_wires().len(), 5);
    assert!(matches!(
        &f.log.edits[3],
        (EditCause::Undo, edits) if matches!(edits[..], [GraphEdit::NodesAdded { .. }])
    ));

    f.ctrl('z');

    assert_eq!(
        f.log.edits[4],
        (
            EditCause::Undo,
            vec![GraphEdit::WireRemoved(Wire::new(NUMBER, 0, ADD, 1))]
        )
    );

    f.ctrl('z');

    assert_eq!(
        f.log.edits[5],
        (
            EditCause::Undo,
            vec![GraphEdit::NodesMoved {
                nodes: vec![PRINT],
                delta: point(-40, -20),
            }]
        )
    );
    assert_eq!((f.sorted_nodes(), f.sorted_wires()), (nodes, start));
    assert!(!f.graph().can_undo());
    assert!(f.graph().can_redo());

    // Nothing is left to undo: the key does nothing.
    f.ctrl('z');

    assert_eq!(f.log.edits.len(), 6);

    // Redo makes them again, first first: Ctrl+Y, and Ctrl+Shift+Z.
    f.ctrl('y');
    f.key_with(Key::Char('z'), Modifiers::CTRL | Modifiers::SHIFT);
    f.ctrl('y');

    assert_eq!(
        (f.sorted_nodes(), f.sorted_wires()),
        (edited_nodes, edited_wires)
    );
    assert!(
        f.log.edits[6..]
            .iter()
            .all(|(cause, _)| *cause == EditCause::Redo)
    );
    assert_eq!(f.log.edits[6].1, f.log.edits[0].1, "redo repeats the edit");
    assert!(!f.graph().can_redo());
}

#[test]
fn a_new_edit_forgets_what_was_undone() {
    let mut f = Fixture::new();

    f.drag(NUMBER_OUT, ADD_B);
    f.ctrl('z');

    assert!(f.graph().can_redo());

    f.drag((500, 110), (540, 130));

    assert!(!f.graph().can_redo());

    f.ctrl('y');

    assert_eq!(f.log.edits.len(), 3, "an edit, its undo, and the new edit");
}

#[test]
fn undo_and_redo_from_code_return_the_edits_and_post_nothing() {
    let mut f = Fixture::new();

    f.drag(NUMBER_OUT, ADD_B);

    let mut undone = None;
    let mut redone = None;

    f.change(|graph| undone = graph.undo());

    assert_eq!(
        undone,
        Some(vec![GraphEdit::WireRemoved(Wire::new(NUMBER, 0, ADD, 1))])
    );

    f.change(|graph| redone = graph.redo());

    assert_eq!(
        redone,
        Some(vec![GraphEdit::WireAdded(Wire::new(NUMBER, 0, ADD, 1))])
    );
    assert_eq!(f.log.edits.len(), 1, "only the user's own edit was posted");

    f.change(|graph| {
        assert!(graph.redo().is_none());
    });
}

#[test]
fn changing_the_graph_from_code_forgets_the_undo_steps() {
    let mut f = Fixture::new();

    f.drag(NUMBER_OUT, ADD_B);
    f.click((300, 50));

    assert!(f.graph().can_undo());

    f.change(|graph| {
        assert!(graph.add_node(Node::new(9, "Extra").at(40, 240)));
        assert!(
            !graph.add_node(Node::new(9, "Again")),
            "the number is taken"
        );
    });

    assert!(!f.graph().can_undo());

    f.change(|graph| {
        assert!(graph.remove_node(ADD));
        assert!(!graph.remove_node(ADD));
    });

    // The node's wires went with it, and it is no longer selected.
    assert_eq!(
        f.sorted_wires(),
        vec![
            Wire::new(TEXT, 0, FORMAT, 1),
            Wire::new(FORMAT, 0, PRINT, 0)
        ]
    );
    assert!(f.graph().selection().is_empty());

    f.change(|graph| {
        assert!(graph.remove_wire(Wire::new(TEXT, 0, FORMAT, 1)));
        // An input takes one wire from code too.
        assert!(!graph.add_wire(Wire::new(TEXT, 0, PRINT, 0)));
        graph.clear();
    });

    assert!(f.graph().nodes().is_empty());
    assert!(f.graph().wires().is_empty());
    assert!(f.log.edits.len() == 1, "changes from code post nothing");
}

#[test]
fn delete_removes_the_selected_nodes_and_their_wires_as_one_edit() {
    let mut f = Fixture::new();
    let add = f.graph().node(ADD).unwrap().clone();

    f.click((300, 50));
    f.key(Key::Delete);

    assert_eq!(
        f.log.edits,
        vec![(
            EditCause::Edit,
            vec![GraphEdit::NodesRemoved {
                nodes: vec![add],
                wires: vec![Wire::new(NUMBER, 0, ADD, 0), Wire::new(ADD, 0, FORMAT, 0)],
            }]
        )]
    );
    assert!(f.graph().selection().is_empty());
    // Selected by the click, then emptied by the delete.
    assert_eq!(f.log.events, vec!["selection", "selection"]);

    // With nothing selected, the key does nothing.
    f.key(Key::Backspace);

    assert_eq!(f.log.edits.len(), 1);
}

#[test]
fn copy_and_paste_add_the_selected_nodes_with_the_wires_between_them() {
    let mut f = Fixture::new();

    f.click((300, 50));
    f.hold(Modifiers::SHIFT);
    f.click((300, 170));
    f.hold(Modifiers::empty());

    assert_eq!(f.graph().selection(), &[ADD, FORMAT]);

    f.ctrl('c');
    f.ctrl('v');

    // The copies have new numbers, are a little down and to the right, and are selected.
    assert_eq!(f.graph().selection(), &[6, 7]);
    assert_eq!(f.graph().node(6).unwrap().title(), "Add");
    assert_eq!(f.origin(6), point(260, 60));
    assert_eq!(f.origin(7), point(260, 180));
    // Only the wire between the two copied nodes came along.
    assert_eq!(
        f.graph().wires().last(),
        Some(&Wire::new(6, 0, 7, 0)),
        "the wire between the copies"
    );
    assert_eq!(f.graph().wires().len(), 5);
    assert!(matches!(
        &f.log.edits[..],
        [(EditCause::Edit, edits)] if matches!(
            &edits[..],
            [GraphEdit::NodesAdded { nodes, wires }] if nodes.len() == 2 && wires.len() == 1
        )
    ));

    // A second paste goes as far again.
    f.ctrl('v');

    assert_eq!(f.graph().selection(), &[8, 9]);
    assert_eq!(f.origin(8), point(280, 80));

    // Each paste is one undo step.
    f.ctrl('z');
    f.ctrl('z');

    assert_eq!(f.graph().nodes().len(), 5);
    assert_eq!(f.sorted_wires(), sorted(wires()));
    assert!(f.graph().selection().is_empty());
}

#[test]
fn cut_removes_the_selected_nodes_and_paste_brings_them_back() {
    let mut f = Fixture::new();

    f.click((500, 110));
    f.ctrl('x');

    assert!(f.graph().node(PRINT).is_none());
    assert_eq!(f.graph().wires().len(), 3);

    f.ctrl('v');

    // The number is free again; the wire to the cut node is not pasted.
    assert_eq!(f.graph().selection(), &[PRINT]);
    assert_eq!(f.origin(PRINT), point(460, 120));
    assert_eq!(f.graph().wires().len(), 3);
    assert_eq!(f.log.edits.len(), 2);

    // Nothing copied, nothing pasted.
    let mut empty = Fixture::new();

    empty.ctrl('v');
    empty.ctrl('c');

    assert!(empty.log.edits.is_empty());
}

#[test]
fn ctrl_a_selects_every_node() {
    let mut f = Fixture::new();

    f.click((20, 300));
    f.ctrl('a');

    assert_eq!(f.graph().selection().len(), 5);
    assert_eq!(f.log.events, vec!["selection"]);

    f.ctrl('a');

    assert_eq!(f.log.events.len(), 1, "nothing changed the second time");
}

#[test]
fn a_click_selects_a_node_and_inverts_its_title_bar() {
    let mut f = Fixture::new();
    let title = rect(41, 41, 140, 22);

    assert!(
        f.last_paint()
            .contains(&PaintCall::FillRect(title, Color::RGB(235, 235, 235)))
    );

    f.click((100, 50));

    assert_eq!(f.graph().selection(), &[NUMBER]);
    assert!(
        f.last_paint()
            .contains(&PaintCall::FillRect(title, Color::BLACK))
    );
    // The node pressed comes to the front.
    assert_eq!(f.graph().nodes().last().map(Node::id), Some(NUMBER));

    f.click((20, 300));

    assert!(f.graph().selection().is_empty());
    assert_eq!(f.log.events, vec!["selection", "selection"]);
    assert!(f.log.edits.is_empty());
}

#[test]
fn shift_extends_the_selection_and_a_rubber_band_selects_what_it_touches() {
    let mut f = Fixture::new();

    f.drag((20, 20), (200, 200));

    assert_eq!(f.graph().selection(), &[NUMBER, TEXT]);
    assert_eq!(f.log.events, vec!["selection"]);

    f.hold(Modifiers::SHIFT);
    f.click((300, 50));

    assert_eq!(f.graph().selection(), &[NUMBER, TEXT, ADD]);

    f.click((100, 50));

    assert_eq!(f.graph().selection(), &[TEXT, ADD]);

    f.hold(Modifiers::empty());
    f.change(|graph| graph.set_selection(&[PRINT, PRINT, 77]));

    assert_eq!(f.graph().selection(), &[PRINT]);
    assert_eq!(f.log.events.len(), 3, "selecting from code emits nothing");
}

#[test]
fn the_rubber_band_is_dotted() {
    let mut f = Fixture::new();

    f.press((20, 220));
    f.move_to((120, 300));

    let calls = f.last_paint();

    assert!(calls.contains(&PaintCall::DitherOverlay(
        rect(21, 221, 101, 1),
        Color::BLACK
    )));
    assert!(calls.contains(&PaintCall::DitherOverlay(
        rect(21, 221, 1, 81),
        Color::BLACK
    )));

    f.key(Key::Escape);
    f.release((120, 300));

    assert!(f.log.events.is_empty());
}

#[test]
fn dragging_a_selected_node_moves_the_whole_selection() {
    let mut f = Fixture::new();

    f.drag((20, 20), (200, 200));
    f.drag((100, 50), (130, 90));

    assert_eq!(f.origin(NUMBER), point(70, 80));
    assert_eq!(f.origin(TEXT), point(70, 180));
    assert_eq!(
        f.log.edits,
        vec![(
            EditCause::Edit,
            vec![GraphEdit::NodesMoved {
                nodes: vec![NUMBER, TEXT],
                delta: point(30, 40),
            }]
        )]
    );
    // The wire follows its node.
    assert_eq!(
        f.graph()
            .node(NUMBER)
            .unwrap()
            .port_position(PortSide::Output, 0),
        Some(point(210, 112))
    );
}

#[test]
fn a_press_that_barely_moves_is_a_click_and_clicking_one_of_several_selects_it() {
    let mut f = Fixture::new();

    f.drag((20, 20), (200, 200));
    f.drag((100, 50), (101, 51));

    assert_eq!(f.origin(NUMBER), point(40, 40));
    assert_eq!(f.graph().selection(), &[NUMBER]);
    assert!(f.log.edits.is_empty());
}

#[test]
fn a_drag_snaps_to_the_grid_and_stays_inside_the_content() {
    let mut f = Fixture::around(mockup().grid(CanvasGrid::Dots { spacing: 20 }).snap(true));

    assert!(f.graph().snaps());
    assert_eq!(f.graph().get_grid(), CanvasGrid::Dots { spacing: 20 });

    f.drag((500, 110), (533, 137));

    assert_eq!(f.origin(PRINT), point(480, 120));

    f.drag((100, 50), (0, 0));

    assert_eq!(f.origin(NUMBER), point(0, 0));
    assert_eq!(
        f.log.edits[1].1,
        vec![GraphEdit::NodesMoved {
            nodes: vec![NUMBER],
            delta: point(-40, -40),
        }]
    );

    // The arrow keys nudge by a grid step while snapping, and by a pixel otherwise.
    f.key(Key::Right);

    assert_eq!(f.origin(NUMBER), point(20, 0));

    f.change(|graph| graph.set_snap(false));
    f.key(Key::Down);

    assert_eq!(f.origin(NUMBER), point(20, 1));

    // At the content's edge there is nowhere to go.
    f.key(Key::Left);
    f.key(Key::Left);
    f.change(|graph| graph.set_snap(true));
    f.key(Key::Left);

    assert_eq!(f.origin(NUMBER), point(0, 1));

    let edits = f.log.edits.len();

    f.key(Key::Left);

    assert_eq!(f.log.edits.len(), edits);
}

#[test]
fn in_outline_mode_the_nodes_move_on_release() {
    let mut f = Fixture::new();

    f.change(|graph| graph.set_drawing_mode(Some(DrawingMode::Outline)));
    f.press((500, 110));
    f.move_to((540, 130));

    assert_eq!(f.origin(PRINT), point(440, 100), "not moved yet");
    assert!(f.last_paint().contains(&PaintCall::DitherOverlay(
        rect(481, 121, 140, 1),
        Color::BLACK
    )));

    f.release((540, 130));

    assert_eq!(f.origin(PRINT), point(480, 120));
    assert_eq!(f.log.edits.len(), 1);
}

#[test]
fn escape_cancels_a_drag_of_nodes() {
    let mut f = Fixture::new();

    f.press((500, 110));
    f.move_to((540, 130));

    assert_eq!(f.origin(PRINT), point(480, 120), "moved live");

    f.key(Key::Escape);
    f.release((540, 130));

    assert_eq!(f.origin(PRINT), point(440, 100));
    assert!(f.log.edits.is_empty());
}

#[test]
fn the_wheel_scrolls_and_stops_at_the_edges() {
    let mut f = Fixture::new();

    f.move_to((100, 50));
    f.wheel(0, 1);

    assert_eq!(f.graph().offset(), point(0, 0));
    assert!(f.log.events.is_empty());

    f.wheel(0, -1);

    assert_eq!(f.graph().offset(), point(0, 60));

    f.hold(Modifiers::SHIFT);
    f.wheel(0, -1);

    assert_eq!(f.graph().offset(), point(60, 60));

    f.hold(Modifiers::empty());
    f.wheel(0, -100);

    assert_eq!(f.graph().offset(), point(60, 1100));
    assert_eq!(
        f.log.events,
        vec!["view 1 0,60", "view 1 60,60", "view 1 60,1100"]
    );
}

#[test]
fn ctrl_wheel_zooms_around_the_pointer_within_the_canvas_view_s_limits() {
    let mut f = Fixture::new();

    f.move_to((100, 50));
    f.hold(Modifiers::CTRL);
    f.wheel(0, 1);

    assert_eq!(f.graph().get_zoom(), 1.25);
    assert_eq!(f.graph().offset(), point(25, 13));
    // The content point under the pointer is the one that was there before.
    assert_eq!(f.graph().to_content(point(100, 50)), point(100, 50));
    assert_eq!(f.graph().to_view(point(100, 50)), point(100, 50));
    assert_eq!(f.log.events, vec!["view 1.25 25,13"]);

    f.wheel(0, -1);

    assert_eq!(f.graph().get_zoom(), 1.0);
    assert_eq!(f.graph().offset(), point(0, 0));

    f.wheel(0, 100);

    assert_eq!(
        f.graph().get_zoom(),
        pushrod_extra_widgets::canvas_view::MAX_ZOOM
    );

    f.wheel(0, -100);

    assert_eq!(
        f.graph().get_zoom(),
        pushrod_extra_widgets::canvas_view::MIN_ZOOM
    );
}

#[test]
fn wiring_and_selecting_follow_the_zoom_and_the_offset() {
    let mut f = Fixture::new();

    f.change(|graph| {
        graph.set_zoom(2.0);
        graph.scroll_to(point(100, 40));
    });

    assert!(f.log.events.is_empty(), "the view changed from code");
    assert_eq!(f.graph().node_at(point(100, 50)), Some(NUMBER));
    assert_eq!(f.graph().node_at(point(20, 300)), None);

    // The Number node's output is at (360, 144) of the zoomed content.
    f.drag((260, 104), (380, 144));

    assert!(f.graph().wires().contains(&Wire::new(NUMBER, 0, ADD, 1)));

    f.click((120, 70));

    assert_eq!(f.graph().selection(), &[NUMBER]);
}

#[test]
fn the_middle_button_and_space_with_the_left_button_pan() {
    let mut f = Fixture::new();

    f.press_with(MouseButton::Middle, (300, 200));
    f.move_to((250, 180));
    f.release_with(MouseButton::Middle, (250, 180));

    assert_eq!(f.graph().offset(), point(50, 20));

    f.key(Key::Char(' '));
    f.drag((300, 200), (280, 190));

    assert_eq!(f.graph().offset(), point(70, 30));
    assert!(f.graph().selection().is_empty());
    assert_eq!(f.log.events, vec!["view 1 50,20", "view 1 70,30"]);
}

#[test]
fn the_minimap_shows_the_content_and_brings_the_part_pressed_into_view() {
    let mut f = Fixture::new();
    let frame = rect(475, 305, 120, 90);

    assert!(f.graph().has_minimap());

    let calls = f.last_paint();

    assert!(calls.contains(&PaintCall::Rect(frame, Color::BLACK)));
    // The Number node, 140 by 46 at (40, 40), at six hundredths of its size.
    assert!(calls.contains(&PaintCall::FillRect(
        rect(477, 307, 8, 3),
        Color::RGB(150, 150, 150)
    )));
    // The part in view: 600 by 400 of 2000 by 1500.
    assert!(calls.contains(&PaintCall::Rect(rect(475, 305, 36, 24), Color::BLACK)));

    // The middle of the minimap is the middle of the content.
    f.click((534, 349));

    assert_eq!(f.graph().offset(), point(700, 550));
    assert!(f.graph().selection().is_empty());

    // Dragging in it pans as the pointer moves.
    f.press((534, 349));
    f.move_to((594, 394));

    assert_eq!(f.graph().offset(), point(1400, 1100));

    f.release((594, 394));

    assert_eq!(
        f.log.events,
        vec!["view 1 700,550", "view 1 1400,1100"],
        "panning from the minimap reports the view"
    );

    f.change(|graph| {
        graph.set_minimap(false);
        graph.scroll_to(point(0, 0));
    });

    assert!(
        !f.last_paint()
            .contains(&PaintCall::Rect(frame, Color::BLACK))
    );

    // Without a minimap, a press there is a press on empty space.
    f.click((100, 50));
    f.click((534, 349));

    assert_eq!(f.graph().offset(), point(0, 0));
    assert!(f.graph().selection().is_empty());
}

#[test]
fn nodes_and_wires_outside_the_viewport_are_not_painted() {
    let mut f = Fixture::new();

    f.change(|graph| {
        assert!(graph.add_node(Node::new(8, "Far").at(1500, 1200).input("In", "text")));
        assert!(graph.add_node(Node::new(9, "Farther").at(1700, 1300).output("Out", "text")));
        assert!(graph.add_wire(Wire::new(9, 0, 8, 0)));
    });

    let titles = |f: &Fixture| -> Vec<String> {
        f.last_paint()
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, _) => Some(text),
                _ => None,
            })
            .collect()
    };
    let (_, lines) = text_and_lines(&f.last_paint());

    assert!(titles(&f).contains(&"Add".to_string()));
    assert!(!titles(&f).contains(&"Far".to_string()));

    f.change(|graph| graph.scroll_to(point(1400, 1100)));

    let (_, far_lines) = text_and_lines(&f.last_paint());

    assert!(titles(&f).contains(&"Far".to_string()));
    assert!(!titles(&f).contains(&"Add".to_string()));
    assert!(
        far_lines < lines,
        "one wire in view instead of the mockup's four"
    );
}

#[test]
fn a_500_node_graph_pans_and_zooms_smoothly() {
    let mut graph = NodeGraph::new(size(6000, 3000)).at(10, 10).size(602, 402);

    // Twenty rows of twenty-five nodes, each wired to the next.
    for index in 0..500u64 {
        let (column, row) = ((index % 25) as i32, (index / 25) as i32);

        assert!(
            graph.add_node(
                Node::new(index + 1, format!("Node {}", index + 1))
                    .at(20 + column * 200, 20 + row * 120)
                    .input("In", "number")
                    .output("Out", "number"),
            )
        );
    }

    for index in 1..500u64 {
        assert!(graph.add_wire(Wire::new(index, 0, index + 1, 0)));
    }

    let mut f = Fixture::around(graph);

    assert_eq!(f.graph().nodes().len(), 500);
    assert_eq!(f.graph().wires().len(), 499);

    // Only the twelve nodes in view are drawn: a title and two port names each.
    let (texts, lines) = text_and_lines(&f.last_paint());

    assert_eq!(texts, 36);
    assert!(lines < 20 * 40, "only the wires near the viewport: {lines}");

    // Panning across the whole graph, and zooming out and back in, never draws more than what
    // is in view, and a hundred frames of it take a small part of the time a hundred frames
    // have at 60 frames a second, even unoptimized.
    let started = Instant::now();

    f.move_to((300, 200));

    for step in 0..40 {
        f.wheel(if step % 2 == 0 { -3 } else { 0 }, -1);

        let (texts, lines) = text_and_lines(&f.last_paint());

        assert!(texts <= 60, "{texts} texts at step {step}");
        assert!(lines < 30 * 40, "{lines} lines at step {step}");
    }

    f.hold(Modifiers::CTRL);

    for _ in 0..12 {
        f.wheel(0, -1);
    }

    // Zoomed all the way out, every node is in view, as a box without text.
    assert_eq!(
        f.graph().get_zoom(),
        pushrod_extra_widgets::canvas_view::MIN_ZOOM
    );

    let (texts, lines) = text_and_lines(&f.last_paint());

    assert_eq!(texts, 0, "text too small to read is left out");
    assert!(lines <= 499 * 40);

    for _ in 0..12 {
        f.wheel(0, 1);
    }

    f.hold(Modifiers::empty());

    for _ in 0..36 {
        f.wheel(2, 1);
    }

    assert!(
        started.elapsed() < Duration::from_secs(10),
        "a hundred frames took {:?}",
        started.elapsed()
    );
    assert!(f.log.edits.is_empty());
    assert!(f.log.events.iter().all(|event| event.starts_with("view")));
}

#[test]
fn a_viewport_too_small_for_the_minimap_shows_none() {
    let mut f = Fixture::around(mockup().size(202, 152));

    assert!(f.graph().has_minimap(), "asked for, but there is no room");

    // The press that would be in the minimap's corner is a press on empty space.
    f.click((100, 50));
    f.click((190, 140));

    assert_eq!(f.graph().offset(), point(0, 0));
    assert!(f.graph().selection().is_empty());
}

#[test]
fn the_graph_tells_a_screen_reader_what_it_holds() {
    let mut f = Fixture::new();

    f.click((100, 50));

    assert_eq!(
        f.graph().accessibility().value.as_deref(),
        Some("5 nodes, 4 wires, 1 selected")
    );
    assert_eq!(f.graph().content_size(), size(2000, 1500));
}
