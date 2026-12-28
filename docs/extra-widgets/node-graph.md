# Node graph editor: widget roadmap

> **Issue:** [#784](https://github.com/KenSuenobu/rust-pushrod/issues/784) (extra-widgets 7.10) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** L
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/node-graph.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Nodes with input and output ports, connected by wires, on a surface that pans and zooms like the canvas view.

Workflow, audio and shader tools, and later a visual way to wire up behaviors in Chassis, need a node editor.

*Ideas from:* the node editors of Blender and of Unreal Engine's Blueprints, the QtNodes library for Qt, the node editor add-ons of Dear ImGui and egui, and the patchers of Max and Pure Data. Names, look, and behavior are Pushrod's own.

## What it does

`NodeGraph` shows `Node`s and `Wire`s. A node is a titled box with its input ports down its left side and its output ports down its right; a port has a name and a type; a wire goes from an output to an input. The application owns the graph: it numbers the nodes, gives the widget the nodes and wires to show, and decides what they mean. The widget lets the user edit what is shown and reports each edit, for the application to make the same change to its own model.

- **Wiring**: dragging from a port to a port connects them, if they are an output and an input, on two nodes, whose types have the same name. While a wire is dragged, the ports it cannot go to are dithered, and it snaps to one it can. An input takes one wire, so a wire dropped on a wired input takes the other's place; an output takes any number. Dragging from a wired input picks its wire up: dropped on another input it moves, dropped on empty space it is removed.
- **Selecting and moving**: as on the canvas view. A click selects a node (Shift or Ctrl adds or removes it), dragging over empty space draws a rubber band, dragging a selected node moves the selection, live or as dotted outlines, and the arrow keys nudge it. With a grid and snapping, moved nodes land on the grid.
- **Editing**: Delete removes the selected nodes and their wires. Ctrl+C, Ctrl+X, and Ctrl+V copy, cut, and paste them with the wires between them; pasted nodes get numbers no node has. Ctrl+A selects every node.
- **Undo**: every edit is one step. Ctrl+Z undoes the last, and Ctrl+Y or Ctrl+Shift+Z makes it again. An undo is reported as the edits that undo.
- **Panning and zooming**: the wheel scrolls, Ctrl+wheel zooms around the pointer, and the middle button, or the left button with Space held, pans, within the canvas view's zoom limits.
- **Minimap**: the whole content in the lower right-hand corner, with a mark for each node and an outline of the part in view. Pressing or dragging in it brings that part into view.
- **Large graphs**: only the nodes and wires in the viewport are painted, and text too small to read is left out, so a graph of 500 nodes pans and zooms smoothly.

It is one self-drawn widget rather than a composite over `CanvasView`: the canvas view joins whole items with straight or right-angled connectors and covers them with an overlay, so ports and curved wires cannot be layered on it. It takes the canvas view's gestures, zoom limits, grid, snapping, and `ViewChanged` event, and shares its code for them.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.10: Node graph editor](../mockups/xw-7.10-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and glyphs; a node is a white box with a gray title bar, inverted when selected; a port is a small square on the node's edge, filled when it has a wire; a wire is a one-pixel curve. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `GraphEdited { id, edits, cause }` | The user edited the graph, or undid or redid an edit | `on_graph_edit(id, ..)` |
| `SelectionChanged { id }` | The user selected other nodes, or none | `on_selection_change(id, ..)` |
| `ViewChanged { id, zoom, offset }` | The user zoomed or panned | `on_view_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Wires connect only compatible ports
- [x] Editing undoes and redoes
- [x] A 500-node graph pans and zooms smoothly

## Depends on

Extra widgets: 4.14 ([#304](https://github.com/KenSuenobu/rust-pushrod/issues/304)), whose pan, zoom, grid, and `ViewChanged` it uses.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/node_graph.rs (new)`, with `node_graph/model.rs` and `node_graph/layout.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
