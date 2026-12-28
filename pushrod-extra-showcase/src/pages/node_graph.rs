// Pushrod Extra Showcase: Node Graph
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

//! The Node Graph page, as in the roadmap mockup: a number and a text that are added,
//! formatted, and printed, on a dotted grid with the minimap; Undo and Redo buttons, a button
//! that loads a graph of 500 nodes, one that puts the mockup's graph back, check boxes for
//! snapping and the minimap, and a line at the bottom reporting the last edit.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::canvas_view::{CanvasGrid, DEFAULT_GRID_SPACING, ViewChanged};
use pushrod_extra_widgets::node_graph::{
    EditCause, GraphEdit, GraphEdited, Node, NodeGraph, PortSide, Wire,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("node_graph.rs")));

/// The page's buttons, in the order they are added.
const BUTTONS: [&str; 4] = ["Undo", "Redo", "500 nodes", "Reset"];

/// The page's check boxes, in the order they are added.
const OPTIONS: [&str; 2] = ["Snap to grid", "Minimap"];

/// What the status line shows until something is edited.
const NOTHING: &str = "Nothing changed yet.";

/// How many nodes the 500 nodes button loads, and how many of them are in a row.
const MANY: (u64, u64) = (500, 25);

/// Shows the mockup's graph: a number and a text, added and formatted, then printed.
///
/// # Arguments
///
/// * `graph` - The node graph, which is emptied first.
fn load_mockup(graph: &mut NodeGraph) {
    graph.clear();

    // Each node has a number of the application's own, a title, and typed ports.
    graph.add_node(Node::new(1, "Number").at(40, 40).output("Value", "number"));
    graph.add_node(Node::new(2, "Text").at(40, 140).output("Value", "text"));
    graph.add_node(
        Node::new(3, "Add")
            .at(240, 40)
            .input("A", "number")
            .input("B", "number")
            .output("Sum", "number"),
    );
    graph.add_node(
        Node::new(4, "Format")
            .at(240, 160)
            .input("Value", "number")
            .input("Label", "text")
            .output("Text", "text"),
    );
    graph.add_node(Node::new(5, "Print").at(440, 100).input("Text", "text"));

    // A wire goes from an output to an input of the same type.
    for wire in [
        Wire::new(1, 0, 3, 0),
        Wire::new(3, 0, 4, 0),
        Wire::new(2, 0, 4, 1),
        Wire::new(4, 0, 5, 0),
    ] {
        graph.add_wire(wire);
    }
}

/// Shows a graph of 500 nodes in rows of 25, each wired to the next, to pan and zoom over.
///
/// # Arguments
///
/// * `graph` - The node graph, which is emptied first.
fn load_many(graph: &mut NodeGraph) {
    let (count, columns) = MANY;

    graph.clear();

    for index in 0..count {
        let (column, row) = ((index % columns) as i32, (index / columns) as i32);

        graph.add_node(
            Node::new(index + 1, format!("Step {}", index + 1))
                .at(20 + column * 160, 20 + row * 70)
                .input("In", "number")
                .output("Out", "number"),
        );
    }

    for index in 1..count {
        graph.add_wire(Wire::new(index, 0, index + 1, 0));
    }
}

/// Writes a count with its noun.
///
/// # Arguments
///
/// * `count` - How many.
/// * `noun` - What, in the singular.
///
/// # Returns
///
/// Such as `1 node` or `2 nodes`.
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Names a port by its node's title and its own name.
///
/// # Arguments
///
/// * `graph` - The node graph.
/// * `node` - The node's number.
/// * `side` - The side the port is on.
/// * `index` - The port's place on that side.
///
/// # Returns
///
/// Such as `Add.Sum`; the numbers, such as `3.0`, if the node is gone.
fn port_name(graph: &NodeGraph, node: u64, side: PortSide, index: usize) -> String {
    let named = graph.node(node).and_then(|node| {
        let ports = match side {
            PortSide::Input => node.inputs(),
            _ => node.outputs(),
        };

        ports
            .get(index)
            .map(|port| format!("{}.{}", node.title(), port.name()))
    });

    named.unwrap_or_else(|| format!("{node}.{index}"))
}

/// Writes what some edits did, for the status line.
///
/// # Arguments
///
/// * `graph` - The node graph, to name the ports of a wire.
/// * `edits` - The edits.
///
/// # Returns
///
/// Such as `Connected Number.Value to Add.B.`
pub fn describe(graph: &NodeGraph, edits: &[GraphEdit]) -> String {
    let ends = |wire: &Wire| {
        (
            port_name(graph, wire.from, PortSide::Output, wire.output),
            port_name(graph, wire.to, PortSide::Input, wire.input),
        )
    };
    let parts: Vec<String> = edits
        .iter()
        .map(|edit| match edit {
            GraphEdit::NodesMoved { nodes, delta } => format!(
                "Moved {} by {}, {}",
                counted(nodes.len(), "node"),
                delta.x,
                delta.y
            ),
            GraphEdit::NodesAdded { nodes, wires } => format!(
                "Added {} and {}",
                counted(nodes.len(), "node"),
                counted(wires.len(), "wire")
            ),
            GraphEdit::NodesRemoved { nodes, wires } => format!(
                "Removed {} and {}",
                counted(nodes.len(), "node"),
                counted(wires.len(), "wire")
            ),
            GraphEdit::WireAdded(wire) => {
                let (from, to) = ends(wire);

                format!("Connected {from} to {to}")
            }
            GraphEdit::WireRemoved(wire) => {
                let (from, to) = ends(wire);

                format!("Disconnected {from} from {to}")
            }
            _ => "Edited".to_string(),
        })
        .collect();

    format!("{}.", parts.join("; "))
}

/// The Node Graph page.
#[derive(Debug)]
pub struct NodeGraphPage;

impl Page for NodeGraphPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Node Graph"`.
    fn name(&self) -> &'static str {
        "Node Graph"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.node_graph"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.node_graph"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "Nodes with typed ports, joined by curved wires, on a surface that pans and zooms."
    }

    /// Builds the page: the node graph with the mockup's graph, the buttons, the check boxes,
    /// and a line reporting the last edit.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(624, 410));

        label(
            ui,
            root,
            10,
            10,
            600,
            "Drag from a port to a port, or drag nodes. Ctrl+wheel zooms; the minimap pans.",
        );

        // 2000 by 1500 of content behind a 600 by 300 viewport, with the mockup's dotted grid.
        let mut graph = NodeGraph::new(size(2000, 1500))
            .grid(CanvasGrid::Dots {
                spacing: DEFAULT_GRID_SPACING,
            })
            .snap(true)
            .at(10, 34)
            .size(602, 302);

        // The graph is the application's: the widget shows it, and reports each edit.
        load_mockup(&mut graph);
        ui.widgets().add_child(root, Box::new(graph));

        for (column, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + 88 * column as i32, 346)
                .size(82, 24);

            ui.widgets().add_child(root, Box::new(button));
        }

        for (column, name) in OPTIONS.into_iter().enumerate() {
            let option = CheckBox::new(name)
                .at(372 + 124 * column as i32, 348)
                .size(118, 20)
                .checked(true);

            ui.widgets().add_child(root, Box::new(option));
        }

        let mut status = Text::new(NOTHING).at(10, 380).size(600, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Applies the buttons and the check boxes to the node graph, and reports each edit,
    /// selection, and view change on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(graph) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<NodeGraph>(id).is_some())
        else {
            return;
        };

        let message = match event {
            Event::Toggled { id, checked } => {
                let option = children
                    .iter()
                    .copied()
                    .filter(|&child| ui.get::<CheckBox>(child).is_some())
                    .position(|child| child == *id);
                let (Some(option), Some(view)) = (option, ui.get_mut::<NodeGraph>(graph)) else {
                    return;
                };

                match option {
                    0 => view.set_snap(*checked),
                    _ => view.set_minimap(*checked),
                }

                return;
            }
            Event::Clicked { id, .. } => {
                let button = children
                    .iter()
                    .copied()
                    .filter(|&child| ui.get::<Button>(child).is_some())
                    .position(|child| child == *id);
                let (Some(button), Some(view)) = (button, ui.get_mut::<NodeGraph>(graph)) else {
                    return;
                };

                match button {
                    // Undo and redo from code return the edits, for the application's model.
                    0 => match view.undo() {
                        Some(edits) => format!("Undo: {}", describe(view, &edits)),
                        None => "Nothing to undo.".to_string(),
                    },
                    1 => match view.redo() {
                        Some(edits) => format!("Redo: {}", describe(view, &edits)),
                        None => "Nothing to redo.".to_string(),
                    },
                    2 => {
                        load_many(view);
                        format!(
                            "{} and {}.",
                            counted(view.nodes().len(), "node"),
                            counted(view.wires().len(), "wire")
                        )
                    }
                    _ => {
                        load_mockup(view);
                        view.set_zoom(1.0);
                        view.scroll_to(point(0, 0));
                        NOTHING.to_string()
                    }
                }
            }
            Event::SelectionChanged { id } if *id == graph => {
                let Some(view) = ui.get::<NodeGraph>(graph) else {
                    return;
                };
                let titles: Vec<&str> = view
                    .selection()
                    .iter()
                    .filter_map(|&node| view.node(node).map(Node::title))
                    .collect();

                match titles.len() {
                    0 => "Nothing selected.".to_string(),
                    1..=4 => format!("Selected {}.", titles.join(", ")),
                    count => format!("Selected {count} nodes."),
                }
            }
            Event::Custom(custom) => {
                if let Some(edited) = custom.payload::<GraphEdited>()
                    && edited.id == graph
                    && let Some(view) = ui.get::<NodeGraph>(graph)
                {
                    let what = describe(view, &edited.edits);

                    match edited.cause {
                        EditCause::Undo => format!("Undo: {what}"),
                        EditCause::Redo => format!("Redo: {what}"),
                        _ => what,
                    }
                } else if let Some(view) = custom.payload::<ViewChanged>()
                    && view.id == graph
                {
                    format!(
                        "Zoom {:.2}, offset {}, {}.",
                        view.zoom, view.offset.x, view.offset.y
                    )
                } else {
                    return;
                }
            }
            _ => return,
        };

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
