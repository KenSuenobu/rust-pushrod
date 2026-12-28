// Node Graph: Model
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

//! What a node graph shows: nodes, their ports, the wires between them, and the edits that
//! change them.  Every edit has an inverse, which is what undo applies.

use pushrod::geometry::{Point, Rect, point};

use super::layout;

/// The side of a node a port is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PortSide {
    /// The left side: the port takes a value in.
    Input,
    /// The right side: the port gives a value out.
    Output,
}

/// One port of a [`Node`]: a name, shown beside it, and a type, which decides what it can be
/// wired to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// The name shown beside the port.
    name: String,
    /// The type's name.
    kind: String,
}

impl Port {
    /// Creates a port.
    ///
    /// # Arguments
    ///
    /// * `name` - The name shown beside the port.
    /// * `kind` - The name of its type, such as `"number"`: a wire joins two ports only when
    ///   their types have the same name.
    ///
    /// # Returns
    ///
    /// The port.
    pub fn new(name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
        }
    }

    /// Returns the name shown beside the port.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the name of the port's type.
    ///
    /// # Returns
    ///
    /// The type's name.
    pub fn kind(&self) -> &str {
        &self.kind
    }
}

/// One node of a graph: a titled box with input ports down its left side and output ports down
/// its right side.  The application numbers its nodes; the number is how wires, the selection,
/// and edits refer to one.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::point;
/// use pushrod_extra_widgets::node_graph::{Node, PortSide};
///
/// let mix = Node::new(3, "Mix")
///     .at(200, 40)
///     .input("A", "audio")
///     .input("B", "audio")
///     .output("Out", "audio");
///
/// assert_eq!(mix.inputs().len(), 2);
/// assert_eq!(mix.outputs()[0].kind(), "audio");
/// // Ports sit on the node's left and right edges, in content coordinates.
/// assert_eq!(mix.port_position(PortSide::Input, 0), Some(point(200, 72)));
/// assert_eq!(mix.port_position(PortSide::Output, 1), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The application's number for the node.
    id: u64,
    /// The title shown in the node's title bar.
    title: String,
    /// The node's upper left-hand corner, in content coordinates.
    origin: Point,
    /// The ports on the left side, top to bottom.
    inputs: Vec<Port>,
    /// The ports on the right side, top to bottom.
    outputs: Vec<Port>,
}

impl Node {
    /// Creates a node with no ports, at the content's upper left-hand corner.
    ///
    /// # Arguments
    ///
    /// * `id` - The application's number for the node, different for every node of a graph.
    /// * `title` - The title shown in its title bar.
    ///
    /// # Returns
    ///
    /// The node.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            origin: point(0, 0),
            inputs: Vec::new(),
            outputs: Vec::new(),
        }
    }

    /// Places the node.
    ///
    /// # Arguments
    ///
    /// * `x` - Its left edge, in content coordinates.
    /// * `y` - Its top edge, in content coordinates.
    ///
    /// # Returns
    ///
    /// The node, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.origin = point(x, y);
        self
    }

    /// Adds an input port, below the ones the node has.
    ///
    /// # Arguments
    ///
    /// * `name` - The name shown beside the port.
    /// * `kind` - The name of its type.
    ///
    /// # Returns
    ///
    /// The node, for chaining.
    #[must_use]
    pub fn input(mut self, name: impl Into<String>, kind: impl Into<String>) -> Self {
        self.inputs.push(Port::new(name, kind));
        self
    }

    /// Adds an output port, below the ones the node has.
    ///
    /// # Arguments
    ///
    /// * `name` - The name shown beside the port.
    /// * `kind` - The name of its type.
    ///
    /// # Returns
    ///
    /// The node, for chaining.
    #[must_use]
    pub fn output(mut self, name: impl Into<String>, kind: impl Into<String>) -> Self {
        self.outputs.push(Port::new(name, kind));
        self
    }

    /// Returns the application's number for the node.
    ///
    /// # Returns
    ///
    /// The number.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the node's title.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns where the node is.
    ///
    /// # Returns
    ///
    /// Its upper left-hand corner, in content coordinates.
    pub fn origin(&self) -> Point {
        self.origin
    }

    /// Returns the node's input ports.
    ///
    /// # Returns
    ///
    /// The ports on its left side, top to bottom.
    pub fn inputs(&self) -> &[Port] {
        &self.inputs
    }

    /// Returns the node's output ports.
    ///
    /// # Returns
    ///
    /// The ports on its right side, top to bottom.
    pub fn outputs(&self) -> &[Port] {
        &self.outputs
    }

    /// Returns the rectangle the node's box takes.  Every node is as wide as every other, and
    /// as high as its title bar and its ports need.
    ///
    /// # Returns
    ///
    /// The rectangle, in content coordinates.
    pub fn bounds(&self) -> Rect {
        Rect::new(
            self.origin.x,
            self.origin.y,
            layout::NODE_WIDTH,
            layout::node_height(self.inputs.len().max(self.outputs.len())),
        )
    }

    /// Returns where a port is: the point a wire to it ends at.
    ///
    /// # Arguments
    ///
    /// * `side` - The side the port is on.
    /// * `index` - The port's place on that side, from 0 at the top.
    ///
    /// # Returns
    ///
    /// The port's center, on the node's left or right edge, in content coordinates; `None` if
    /// the node has no such port.
    pub fn port_position(&self, side: PortSide, index: usize) -> Option<Point> {
        let (ports, x) = match side {
            PortSide::Input => (&self.inputs, self.origin.x),
            PortSide::Output => (&self.outputs, self.origin.x + layout::NODE_WIDTH as i32),
        };

        (index < ports.len()).then(|| point(x, self.origin.y + layout::port_offset(index)))
    }

    /// Returns a port.
    ///
    /// # Arguments
    ///
    /// * `side` - The side the port is on.
    /// * `index` - The port's place on that side.
    ///
    /// # Returns
    ///
    /// The port, or `None` if the node has no such port.
    pub(super) fn port(&self, side: PortSide, index: usize) -> Option<&Port> {
        match side {
            PortSide::Input => self.inputs.get(index),
            PortSide::Output => self.outputs.get(index),
        }
    }

    /// Moves the node.
    ///
    /// # Arguments
    ///
    /// * `origin` - Its new upper left-hand corner, in content coordinates.
    pub(super) fn set_origin(&mut self, origin: Point) {
        self.origin = origin;
    }

    /// Gives the node another number.
    ///
    /// # Arguments
    ///
    /// * `id` - The number.
    pub(super) fn set_id(&mut self, id: u64) {
        self.id = id;
    }
}

/// A wire: from an output port of one node to an input port of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wire {
    /// The number of the node the wire starts at.
    pub from: u64,
    /// The place of the output port it starts at, from 0 at the top of that node's right side.
    pub output: usize,
    /// The number of the node the wire ends at.
    pub to: u64,
    /// The place of the input port it ends at, from 0 at the top of that node's left side.
    pub input: usize,
}

impl Wire {
    /// Creates a wire.
    ///
    /// # Arguments
    ///
    /// * `from` - The number of the node the wire starts at.
    /// * `output` - The place of the output port it starts at.
    /// * `to` - The number of the node the wire ends at.
    /// * `input` - The place of the input port it ends at.
    ///
    /// # Returns
    ///
    /// The wire.
    pub fn new(from: u64, output: usize, to: u64, input: usize) -> Self {
        Self {
            from,
            output,
            to,
            input,
        }
    }

    /// Tells whether the wire starts or ends at a node.
    ///
    /// # Arguments
    ///
    /// * `node` - The node's number.
    ///
    /// # Returns
    ///
    /// `true` if either end is on the node.
    pub(super) fn touches(&self, node: u64) -> bool {
        self.from == node || self.to == node
    }
}

/// One change the user made to a graph.  The widget has already made it to what it shows; an
/// application that keeps a model of its own makes the same change there.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GraphEdit {
    /// Nodes were moved, all by the same distance.
    NodesMoved {
        /// The numbers of the nodes moved.
        nodes: Vec<u64>,
        /// How far they moved, in content pixels.
        delta: Point,
    },
    /// Nodes were added (pasted, or put back by an undo), with the wires between them.
    NodesAdded {
        /// The new nodes.  A pasted node has a number no node of the graph had.
        nodes: Vec<Node>,
        /// The wires that came with them.
        wires: Vec<Wire>,
    },
    /// Nodes were removed, and with them every wire that started or ended at one.
    NodesRemoved {
        /// The nodes, as they were.
        nodes: Vec<Node>,
        /// The wires removed with them.
        wires: Vec<Wire>,
    },
    /// A wire was connected.
    WireAdded(Wire),
    /// A wire was disconnected.
    WireRemoved(Wire),
}

impl GraphEdit {
    /// Returns the edit that undoes this one.
    ///
    /// # Returns
    ///
    /// The opposite edit.
    pub(super) fn inverse(&self) -> Self {
        match self {
            Self::NodesMoved { nodes, delta } => Self::NodesMoved {
                nodes: nodes.clone(),
                delta: point(-delta.x, -delta.y),
            },
            Self::NodesAdded { nodes, wires } => Self::NodesRemoved {
                nodes: nodes.clone(),
                wires: wires.clone(),
            },
            Self::NodesRemoved { nodes, wires } => Self::NodesAdded {
                nodes: nodes.clone(),
                wires: wires.clone(),
            },
            Self::WireAdded(wire) => Self::WireRemoved(*wire),
            Self::WireRemoved(wire) => Self::WireAdded(*wire),
        }
    }
}

/// The nodes and wires a node graph shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Graph {
    /// The nodes, bottom-most first.
    nodes: Vec<Node>,
    /// The wires, in the order they were connected.
    wires: Vec<Wire>,
}

impl Graph {
    /// Returns the nodes.
    ///
    /// # Returns
    ///
    /// The nodes, bottom-most first.
    pub(super) fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Returns the wires.
    ///
    /// # Returns
    ///
    /// The wires, in the order they were connected.
    pub(super) fn wires(&self) -> &[Wire] {
        &self.wires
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
    pub(super) fn node(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Returns a number no node has: one more than the largest.
    ///
    /// # Returns
    ///
    /// The number.
    pub(super) fn free_id(&self) -> u64 {
        self.nodes
            .iter()
            .map(|node| node.id)
            .max()
            .map_or(1, |id| id.saturating_add(1))
    }

    /// Tells whether a wire joins two ports that may be joined: an output and an input that
    /// both exist, on different nodes, with types of the same name.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if the ports are compatible, whether or not the wire is already there.
    pub(super) fn compatible(&self, wire: Wire) -> bool {
        if wire.from == wire.to {
            return false;
        }

        let output = self
            .node(wire.from)
            .and_then(|node| node.port(PortSide::Output, wire.output));
        let input = self
            .node(wire.to)
            .and_then(|node| node.port(PortSide::Input, wire.input));

        matches!((output, input), (Some(output), Some(input)) if output.kind == input.kind)
    }

    /// Returns the wire that ends at an input port.  An input takes one wire.
    ///
    /// # Arguments
    ///
    /// * `node` - The node's number.
    /// * `input` - The input port's place.
    ///
    /// # Returns
    ///
    /// The wire, or `None` if the port is free.
    pub(super) fn wire_into(&self, node: u64, input: usize) -> Option<Wire> {
        self.wires
            .iter()
            .copied()
            .find(|wire| wire.to == node && wire.input == input)
    }

    /// Adds a node on top of the others.
    ///
    /// # Arguments
    ///
    /// * `node` - The node.
    ///
    /// # Returns
    ///
    /// `false`, and nothing changes, if a node already has its number.
    pub(super) fn add_node(&mut self, node: Node) -> bool {
        if self.node(node.id).is_some() {
            return false;
        }

        self.nodes.push(node);
        true
    }

    /// Removes a node and every wire that starts or ends at it.
    ///
    /// # Arguments
    ///
    /// * `id` - The node's number.
    ///
    /// # Returns
    ///
    /// The node and its wires, or `None` if there is no such node.
    pub(super) fn remove_node(&mut self, id: u64) -> Option<(Node, Vec<Wire>)> {
        let index = self.nodes.iter().position(|node| node.id == id)?;
        let node = self.nodes.remove(index);
        let wires = self.wires_of(&[id]);

        self.wires.retain(|wire| !wire.touches(id));
        Some((node, wires))
    }

    /// Adds a wire between compatible ports, if the input port is free and the wire is not
    /// already there.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if the wire was added.
    pub(super) fn add_wire(&mut self, wire: Wire) -> bool {
        if !self.compatible(wire) || self.wire_into(wire.to, wire.input).is_some() {
            return false;
        }

        self.wires.push(wire);
        true
    }

    /// Removes a wire.
    ///
    /// # Arguments
    ///
    /// * `wire` - The wire.
    ///
    /// # Returns
    ///
    /// `true` if the wire was there.
    pub(super) fn remove_wire(&mut self, wire: Wire) -> bool {
        let before = self.wires.len();

        self.wires.retain(|held| *held != wire);
        self.wires.len() != before
    }

    /// Returns the wires that start or end at any of some nodes.
    ///
    /// # Arguments
    ///
    /// * `nodes` - The nodes' numbers.
    ///
    /// # Returns
    ///
    /// The wires, in the order they were connected.
    pub(super) fn wires_of(&self, nodes: &[u64]) -> Vec<Wire> {
        self.wires
            .iter()
            .copied()
            .filter(|wire| nodes.contains(&wire.from) || nodes.contains(&wire.to))
            .collect()
    }

    /// Returns the wires that both start and end at some nodes.
    ///
    /// # Arguments
    ///
    /// * `nodes` - The nodes' numbers.
    ///
    /// # Returns
    ///
    /// The wires, in the order they were connected.
    pub(super) fn wires_within(&self, nodes: &[u64]) -> Vec<Wire> {
        self.wires
            .iter()
            .copied()
            .filter(|wire| nodes.contains(&wire.from) && nodes.contains(&wire.to))
            .collect()
    }

    /// Moves a node on top of the others.
    ///
    /// # Arguments
    ///
    /// * `id` - The node's number.
    ///
    /// # Returns
    ///
    /// `true` if the order changed.
    pub(super) fn raise(&mut self, id: u64) -> bool {
        match self.nodes.iter().position(|node| node.id == id) {
            Some(index) if index + 1 < self.nodes.len() => {
                let node = self.nodes.remove(index);

                self.nodes.push(node);
                true
            }
            _ => false,
        }
    }

    /// Puts a node somewhere.
    ///
    /// # Arguments
    ///
    /// * `id` - The node's number.
    /// * `origin` - Its new upper left-hand corner, in content coordinates.
    pub(super) fn place(&mut self, id: u64, origin: Point) {
        if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
            node.set_origin(origin);
        }
    }

    /// Makes an edit.  An edit that no longer fits the graph does what it still can: a node
    /// whose number is taken, or a wire whose ports are gone, is left out.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edit.
    pub(super) fn apply(&mut self, edit: &GraphEdit) {
        match edit {
            GraphEdit::NodesMoved { nodes, delta } => {
                for node in self
                    .nodes
                    .iter_mut()
                    .filter(|node| nodes.contains(&node.id))
                {
                    node.origin = point(node.origin.x + delta.x, node.origin.y + delta.y);
                }
            }
            GraphEdit::NodesAdded { nodes, wires } => {
                for node in nodes {
                    self.add_node(node.clone());
                }

                for wire in wires {
                    self.add_wire(*wire);
                }
            }
            GraphEdit::NodesRemoved { nodes, wires } => {
                for node in nodes {
                    self.remove_node(node.id);
                }

                for wire in wires {
                    self.remove_wire(*wire);
                }
            }
            GraphEdit::WireAdded(wire) => {
                self.add_wire(*wire);
            }
            GraphEdit::WireRemoved(wire) => {
                self.remove_wire(*wire);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source with a number and a text output, an adder, and a label that takes text.
    fn sample() -> Graph {
        let mut graph = Graph::default();

        graph.add_node(
            Node::new(1, "Source")
                .at(20, 20)
                .output("Count", "number")
                .output("Name", "text"),
        );
        graph.add_node(
            Node::new(2, "Add")
                .at(220, 20)
                .input("A", "number")
                .input("B", "number")
                .output("Sum", "number"),
        );
        graph.add_node(Node::new(3, "Label").at(420, 20).input("Text", "text"));
        graph
    }

    #[test]
    fn a_node_is_as_high_as_its_longer_side_of_ports() {
        let graph = sample();

        assert_eq!(
            graph.node(1).unwrap().bounds(),
            Rect::new(20, 20, 140, layout::node_height(2))
        );
        assert_eq!(
            graph.node(3).unwrap().bounds().h,
            layout::node_height(1),
            "one port, on either side, is one row"
        );
        assert_eq!(Node::new(9, "Empty").bounds().h, layout::node_height(0));
    }

    #[test]
    fn ports_are_on_the_left_and_right_edges() {
        let graph = sample();
        let add = graph.node(2).unwrap();

        assert_eq!(add.port_position(PortSide::Input, 0), Some(point(220, 52)));
        assert_eq!(add.port_position(PortSide::Input, 1), Some(point(220, 72)));
        assert_eq!(add.port_position(PortSide::Output, 0), Some(point(360, 52)));
        assert_eq!(add.port_position(PortSide::Output, 1), None);
    }

    #[test]
    fn only_an_output_and_an_input_of_the_same_type_on_two_nodes_are_compatible() {
        let graph = sample();

        assert!(graph.compatible(Wire::new(1, 0, 2, 0)), "number to number");
        assert!(graph.compatible(Wire::new(1, 1, 3, 0)), "text to text");
        assert!(!graph.compatible(Wire::new(1, 1, 2, 0)), "text to number");
        assert!(!graph.compatible(Wire::new(1, 0, 3, 0)), "number to text");
        assert!(!graph.compatible(Wire::new(2, 0, 2, 0)), "a node to itself");
        assert!(!graph.compatible(Wire::new(1, 2, 2, 0)), "no such output");
        assert!(!graph.compatible(Wire::new(1, 0, 2, 2)), "no such input");
        assert!(!graph.compatible(Wire::new(7, 0, 2, 0)), "no such node");
    }

    #[test]
    fn an_input_takes_one_wire_and_an_output_many() {
        let mut graph = sample();

        assert!(graph.add_wire(Wire::new(1, 0, 2, 0)));
        assert!(graph.add_wire(Wire::new(1, 0, 2, 1)), "an output fans out");
        assert!(!graph.add_wire(Wire::new(1, 0, 2, 0)), "already there");
        assert!(!graph.add_wire(Wire::new(1, 1, 2, 0)), "incompatible");
        assert_eq!(graph.wire_into(2, 0), Some(Wire::new(1, 0, 2, 0)));
        assert_eq!(graph.wire_into(3, 0), None);
        assert!(graph.remove_wire(Wire::new(1, 0, 2, 1)));
        assert!(!graph.remove_wire(Wire::new(1, 0, 2, 1)));
    }

    #[test]
    fn removing_a_node_removes_its_wires() {
        let mut graph = sample();

        graph.add_wire(Wire::new(1, 0, 2, 0));
        graph.add_wire(Wire::new(1, 1, 3, 0));

        let (node, wires) = graph.remove_node(2).unwrap();

        assert_eq!(node.title(), "Add");
        assert_eq!(wires, vec![Wire::new(1, 0, 2, 0)]);
        assert_eq!(graph.wires(), &[Wire::new(1, 1, 3, 0)]);
        assert!(graph.remove_node(2).is_none());
    }

    #[test]
    fn a_node_number_is_used_once_and_a_free_one_is_past_the_largest() {
        let mut graph = sample();

        assert!(!graph.add_node(Node::new(2, "Again")));
        assert_eq!(graph.nodes().len(), 3);
        assert_eq!(graph.free_id(), 4);
        assert_eq!(Graph::default().free_id(), 1);
    }

    #[test]
    fn raising_a_node_puts_it_on_top() {
        let mut graph = sample();

        assert!(graph.raise(1));
        assert_eq!(
            graph.nodes().iter().map(Node::id).collect::<Vec<_>>(),
            vec![2, 3, 1]
        );
        assert!(!graph.raise(1), "already on top");
        assert!(!graph.raise(8), "no such node");
    }

    #[test]
    fn every_edit_is_undone_by_its_inverse() {
        let mut graph = sample();

        graph.add_wire(Wire::new(1, 0, 2, 0));
        graph.add_wire(Wire::new(1, 1, 3, 0));

        let start = graph.clone();
        let add = graph.node(2).unwrap().clone();
        let edits = [
            GraphEdit::NodesMoved {
                nodes: vec![1, 3],
                delta: point(15, -5),
            },
            GraphEdit::WireRemoved(Wire::new(1, 1, 3, 0)),
            GraphEdit::WireAdded(Wire::new(1, 0, 2, 1)),
            GraphEdit::NodesAdded {
                nodes: vec![Node::new(4, "Copy").at(60, 200).input("In", "number")],
                wires: vec![Wire::new(1, 0, 4, 0)],
            },
            GraphEdit::NodesRemoved {
                nodes: vec![add],
                wires: vec![Wire::new(1, 0, 2, 0), Wire::new(1, 0, 2, 1)],
            },
        ];

        for edit in &edits {
            graph.apply(edit);
        }

        assert_eq!(graph.node(1).unwrap().origin(), point(35, 15));
        assert!(graph.node(2).is_none());
        assert_eq!(graph.wires(), &[Wire::new(1, 0, 4, 0)]);

        for edit in edits.iter().rev() {
            graph.apply(&edit.inverse());
        }

        // The nodes come back on top, so only their order may differ.
        let ordered = |graph: &Graph| {
            let mut nodes = graph.nodes().to_vec();
            let mut wires = graph.wires().to_vec();

            nodes.sort_by_key(Node::id);
            wires.sort_by_key(|wire| (wire.from, wire.output, wire.to, wire.input));
            (nodes, wires)
        };

        assert_eq!(ordered(&graph), ordered(&start));
    }

    #[test]
    fn the_wires_of_nodes_and_the_wires_within_them_differ() {
        let mut graph = sample();

        graph.add_wire(Wire::new(1, 0, 2, 0));
        graph.add_wire(Wire::new(1, 1, 3, 0));

        assert_eq!(graph.wires_of(&[2]), vec![Wire::new(1, 0, 2, 0)]);
        assert!(graph.wires_within(&[2]).is_empty());
        assert_eq!(graph.wires_within(&[1, 2]), vec![Wire::new(1, 0, 2, 0)]);
    }
}
