---
sidebar_position: 10.7
title: Node Graph
description: "Nodes with typed input and output ports, joined by curved wires, on a surface that pans and zooms."
---

# Node Graph

Workflow editors, audio and shader tools, and visual scripting all show the same thing: boxes that take values in and give values out, and wires between them. `NodeGraph` (module `pushrod_extra_widgets::node_graph`, registered as `extra.node_graph`) shows nodes with typed ports and curved wires, and lets the user wire, select, move, delete, copy, and paste them, with undo and redo, on a surface that pans and zooms like the [canvas view](canvas-view.md).

![Six frames of the node graph: five nodes with ports joined by curved wires and a minimap in the corner; a wire dragged from a port, with the ports it cannot go to dithered; the wire connected to a compatible port; two nodes selected with a rubber band, their title bars inverted; the graph after the two nodes and their wires were deleted; and the graph zoomed in, with the part in view outlined in the minimap](/img/screenshots/node-graph.png)

```mermaid
flowchart LR
    Model["The application's model"] -->|"add_node, add_wire"| Graph["NodeGraph"]
    Graph -->|"drag a port to a port"| Check{"Compatible?"}
    Check -->|yes| Edited["GraphEdited"]
    Check -->|no| Nothing["Nothing changes"]
    Graph -->|"move, delete, cut, paste"| Edited
    Graph -->|"Ctrl+Z, Ctrl+Y"| Edited
    Edited -->|"the same edits"| Model
    Graph -->|"wheel, middle button, minimap"| View["ViewChanged"]
```

## The graph

The application owns the graph. It numbers its nodes, gives the widget the nodes and wires to show, and decides what they mean. The widget lets the user edit what is shown, and reports each edit so the application can make the same change to its own model.

| Type | What it is |
|---|---|
| `Node::new(id, title)` | A titled box. `id` is your number for the node, different for every node. Add `.at(x, y)` to place it, in content pixels, and `.input(name, kind)` and `.output(name, kind)` for its ports. |
| `Port` | One port: `name()`, shown beside it, and `kind()`, the name of its type. |
| `Wire::new(from, output, to, input)` | A wire from output number `output` of node `from` to input number `input` of node `to`. Ports are counted from 0 at the top of their side. |

Read a node with `id()`, `title()`, `origin()`, `inputs()`, `outputs()`, `bounds()`, and `port_position(side, index)`, the point a wire to that port ends at. Every node is 140 content pixels wide, and as high as its ports need.

### Compatible ports

A wire connects two ports only when all of this holds:

- one is an output and the other an input,
- they are on two different nodes,
- their types have the same name, such as `"number"` and `"number"`,
- the wire is not already there.

`can_connect(wire)` tells you whether dragging between two ports would connect them. An input takes one wire: a wire the user drops on a wired input takes the other wire's place. An output takes any number of wires.

## Creating one

```rust checked title="src/pipeline.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_extra_widgets::canvas_view::CanvasGrid;
use pushrod_extra_widgets::node_graph::{
    GraphEdit, Node, NodeGraph, NodeGraphCallbacks, Wire,
};

/// The application's own model: the wires of its pipeline.
#[derive(Default)]
pub struct Pipeline {
    /// The wires, in no order.
    pub wires: Vec<Wire>,
}

/// Adds a node graph that shows a small pipeline, and keeps the model's wires in step with
/// what the user connects and disconnects.
///
/// # Arguments
///
/// * `engine` - The engine to add the node graph to.
pub fn build(engine: &mut Engine<Pipeline>) {
    let mut graph = NodeGraph::new(size(2000, 1500))
        .grid(CanvasGrid::Dots { spacing: 20 })
        .snap(true)
        .at(10, 10)
        .size(600, 400);

    graph.add_node(Node::new(1, "Number").at(40, 40).output("Value", "number"));
    graph.add_node(
        Node::new(2, "Add")
            .at(240, 40)
            .input("A", "number")
            .input("B", "number")
            .output("Sum", "number"),
    );
    graph.add_node(Node::new(3, "Print").at(440, 40).input("Text", "text"));
    graph.add_wire(Wire::new(1, 0, 2, 0));

    // A number does not go into a text port.
    assert!(!graph.can_connect(Wire::new(2, 0, 3, 0)));

    let graph = engine.add_widget(graph);

    engine.on_graph_edit(graph, |pipeline, _ui, _id, edited| {
        // The edits arrive in the order to make them in; an undo arrives as the edits that undo.
        for edit in &edited.edits {
            match edit {
                GraphEdit::WireAdded(wire) => pipeline.wires.push(*wire),
                GraphEdit::WireRemoved(wire) => pipeline.wires.retain(|held| held != wire),
                _ => {}
            }
        }
    });
}
```

| Method | What it does |
|---|---|
| `NodeGraph::new(content_size)` | An empty graph, 480 by 320 pixels, over a content area of that size. |
| `add_node(node)`, `remove_node(id)` | Adds a node on top of the others, unless its number is taken; removes a node and its wires. |
| `add_wire(wire)`, `remove_wire(wire)` | Adds a wire if `can_connect` allows it and its input is free; removes a wire. |
| `clear()` | Removes every node and wire. |
| `nodes()`, `wires()`, `node(id)` | What is shown: the nodes, bottom-most first, the wires, and one node. |
| `node_at(point)` | The top-most node at a content point, for a context menu. |
| `can_connect(wire)` | Whether the user could connect that wire. |
| `selection()`, `set_selection(ids)` | The numbers of the selected nodes. |
| `undo()`, `redo()`, `can_undo()`, `can_redo()` | Undoes or redoes the user's last edit, and returns the edits made, for your model. |
| `.zoom(zoom)`, `set_zoom(..)`, `get_zoom()` | The zoom factor, from 0.1 to 8. |
| `offset()`, `scroll_to(offset)` | The point of the zoomed content at the viewport's upper left-hand corner. |
| `to_content(point)`, `to_view(point)` | Converts between viewport and content coordinates. |
| `content_size()` | The size of the content area. |
| `.grid(grid)`, `set_grid(..)`, `get_grid()` | The canvas view's `CanvasGrid`: none, dots, or lines. |
| `.snap(snap)`, `set_snap(..)`, `snaps()` | Whether moved nodes land on the grid. |
| `.minimap(shown)`, `set_minimap(..)`, `has_minimap()` | Whether the minimap is shown. It is by default. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

Changing the graph or the view from code posts no event. Changing the graph from code also forgets the undo steps, since they may no longer fit it.

## Edits and undo

Each thing the user does is one undo step, reported as a list of `GraphEdit`s:

| Edit | What happened |
|---|---|
| `GraphEdit::NodesMoved { nodes, delta }` | The nodes with those numbers moved by `delta`, in content pixels. |
| `GraphEdit::NodesAdded { nodes, wires }` | Nodes were pasted, or put back by an undo, with those wires. |
| `GraphEdit::NodesRemoved { nodes, wires }` | Nodes were deleted or cut, and those wires with them. |
| `GraphEdit::WireAdded(wire)` | A wire was connected. |
| `GraphEdit::WireRemoved(wire)` | A wire was disconnected. |

A wire dropped on a wired input is two edits in one step: the old wire removed, then the new one added. An undo is reported as the edits that undo, in the order to make them in, so the same code keeps your model right for edits, undos, and redos. `cause` says which it was: `EditCause::Edit`, `Undo`, or `Redo`. The widget keeps the last 200 steps.

Pasted nodes get numbers no node of the graph has, starting one past the largest. The copy is the widget's own: it does not go to the system clipboard.

## Large graphs

Only the nodes and wires in the viewport are painted, and text that would be smaller than six points is left out. A graph of 500 nodes pans and zooms with the work of the dozen nodes in view; zoomed all the way out, every node is a box without text.

The minimap, in the lower right-hand corner, shows the whole content: a gray mark for each node (black when selected), and an outline of the part in view. A viewport less than twice the minimap's size shows none.

### In a form file

`extra.node_graph` takes the common properties and these. It starts with no nodes; add them with `add_node` and `add_wire`.

| Property | What it holds | Default |
|---|---|---|
| `content_width`, `content_height` | The content area's size, in pixels (numbers) | 4000, 3000 |
| `zoom` | The zoom factor (a number) | 1 |
| `grid` | `none`, `dots`, or `lines` | `none` |
| `grid_spacing` | The distance between grid marks, in pixels (a number) | 20 |
| `snap` | Whether moved nodes land on the grid (`true` or `false`) | `false` |
| `minimap` | Whether the minimap is shown (`true` or `false`) | `true` |

## Mouse and keyboard

| Input | What it does |
|---|---|
| Drag from a port to a port | Connects them, if they are compatible. The ports the wire cannot go to are dithered, and the wire snaps to one it can. |
| Drag from a wired input | Picks its wire up: drop it on another input to move it, on empty space to remove it. |
| Click a node | Selects it and brings it to the front. Shift or Ctrl adds it to the selection or takes it out. |
| Drag over empty space | Draws a rubber band that selects the nodes it touches. A click on empty space selects nothing. |
| Drag a selected node | Moves the selection, kept inside the content. In the outline [drawing mode](../platforms/drawing-modes.md), dotted outlines move and the nodes follow on release. |
| Arrow keys | Nudge the selection by a pixel, or by a grid step while snapping. |
| Delete, Backspace | Removes the selected nodes and their wires. |
| Ctrl+C, Ctrl+X, Ctrl+V | Copies, cuts, and pastes the selected nodes with the wires between them. |
| Ctrl+A | Selects every node. |
| Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z | Undoes the last edit; makes it again. |
| Wheel, Shift+wheel | Scrolls down and up, or sideways. |
| Ctrl+wheel | Zooms around the pointer. |
| Middle button, or Space and the left button | Pans. |
| Press or drag in the minimap | Brings that part of the content to the middle of the viewport. |
| Escape | Abandons a drag. |

On macOS, Command works as Ctrl does.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `GraphEdited { id, edits, cause }` (a custom event) | The user edited the graph, or undid or redid an edit. The widget already shows the change | `on_graph_edit(id, \|state, ui, id, edited\| ..)`, from `NodeGraphCallbacks` |
| `SelectionChanged { id }` | The user selected other nodes, or none | `on_selection_change(id, \|state, ui\| ..)` |
| `ViewChanged { id, zoom, offset }` (the canvas view's custom event) | The user zoomed or panned | `on_view_change(id, \|state, ui, id, zoom, offset\| ..)`, from `CanvasViewCallbacks` |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Node Graph**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the node editors of Blender and of Unreal Engine's Blueprints, the QtNodes library for Qt, the node editor add-ons of Dear ImGui and egui, and the patchers of Max and Pure Data. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
