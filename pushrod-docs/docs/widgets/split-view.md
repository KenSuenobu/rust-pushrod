---
sidebar_position: 18.99
title: Split View
description: Two or more panes with draggable dividers between them, for list-and-detail screens and sidebars, with minimum and maximum sizes, collapsible panes, stretch factors, and an outline drawing mode.
---

# Split View

`SplitView` (module `pushrod_widgets::split_view`): two or more panes side by side, or stacked, with a divider between each pair. It is for list-and-detail screens, editors with a sidebar, and browsers with a preview. Dragging a divider resizes the panes next to it; double-clicking it collapses the smaller one. Each pane is a [Panel](panel.md) that the application adds its widgets to, often a [Container](container.md).

The split view is a [composite widget](../guides/composite-widgets.md): its panes and dividers are parts that can be retrieved and restyled.

![A list of mail folders in the left pane and a message in the right, with the gray divider moved to 220 pixels](/img/screenshots/split-view.png)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Dragging: press on a divider
    Dragging --> Dragging: move (live: panes resize, ValueChanged)
    Dragging --> Idle: release (outline: panes resize, ValueChanged)
    Idle --> Idle: double-click a divider (collapse or restore, ValueChanged)
```

## Creating it

```rust checked title="src/mail.rs"
use pushrod::engine::Engine;
use pushrod::layout::Anchors;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;

/// A fictional mail window: folders on the left, a message on the right.
pub fn build_mail(engine: &mut Engine) -> WidgetId {
    let split = engine.add_widget(
        SplitView::new(SplitDirection::Horizontal)
            .at(14, 14)
            .size(452, 160)
            .pane(Pane::new(140).min(80).collapsible())
            .pane(Pane::new(300).min(160)),
    );
    let panes = engine
        .widgets()
        .get_as::<SplitView>(split)
        .map(SplitView::panes)
        .unwrap_or_default();

    if let [folders, message] = panes[..] {
        // Anchored left and right, the list follows its pane's width as the divider moves.
        let mut list = ListView::new(VecModel::new(["Inbox", "Drafts", "Sent", "Archive"]))
            .size(140, 82);

        list.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP);
        engine.add_child_widget(folders, list);
        engine.add_child_widget(message, Text::new("Subject: Weekly report").at(14, 6).size(272, 20));
    }

    split
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `SplitView::new(direction)` | `SplitDirection` | required | `Horizontal` puts the panes side by side (the dividers are dragged left and right); `Vertical` stacks them (dragged up and down). |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `300, 200` | Width and height in pixels, including the one-pixel border. |
| `pane(pane)` | `Pane` | none | Adds a pane after the others. Add at least two, before the split view is added to the window. |
| `outline_mode()` | none | follows the engine | Starts in outline mode of its own (see below). |

Each pane is described by a `Pane` (module `pushrod_widgets::split_view::sizing`):

| Setter | Default | Meaning |
|---|---|---|
| `Pane::new(size)` | required | The starting size along the split, in pixels. |
| `min(px)` | `0` | Dragging and resizing never make the pane smaller. |
| `max(px)` | none | Dragging and resizing never make the pane larger. A maximum below the minimum is raised to it. |
| `stretch(n)` | `0` | The pane's share of space gained or lost when the split view is resized. |
| `collapsible()` | off | A double-click on a divider next to the pane can collapse it. |

When the panes do not fill the split view exactly, the difference is shared as on a resize.

## Dragging

Dragging a divider resizes the two panes next to it and no others. The divider stops where either pane would go below its minimum or above its maximum. A divider is 6 pixels thick.

Over a divider the pointer shows the [column-resize shape](../events/pointer-shapes.md) (row-resize when the panes are stacked), and keeps it while the divider is dragged, even outside it. Over the panes it shows the arrow.

### Outline mode

In outline mode only a line follows the pointer while a divider is dragged. The panes are resized once, when the button is released. This is faster on slow machines and software renderers, since nothing but the line is redrawn while dragging.

A split view follows the engine's [drawing mode](../platforms/drawing-modes.md) (`engine.set_drawing_mode(DrawingMode::Outline)`, or `Auto`). `set_outline_mode(true)` gives one split view outline mode of its own whatever the engine does, and `set_outline_mode(false)` makes it follow the engine again. Either can be called at any time; a drag in progress finishes in the mode it started in.

![The same window halfway through a drag in outline mode: the divider is still at 140 pixels and a black line marks where it will go](/img/screenshots/split-view-outline.png)

## Collapsing

Double-clicking a divider collapses the smaller of the two panes next to it (the first one when they are the same size), if that pane is collapsible. The pane is hidden and the other neighbor takes its space. Double-clicking the divider again restores the pane to its earlier size, taken from the other neighbor as far as that pane's minimum allows. A divider next to a collapsed pane cannot be dragged. `toggle_collapse(divider)` does the same from code.

## Resizing

When the split view gets larger or smaller, the change is shared by stretch factor: a pane with `stretch(2)` gets twice what a pane with `stretch(1)` gets, and a pane with `0` keeps its size. When no pane has a stretch factor, the last pane takes it all. A pane that reaches its minimum or maximum stops, and the others share what is left. Collapsed panes stay collapsed.

## Saving positions

`positions()` gives where each divider starts, in pixels from the inside of the split view's left (or top) border. Give them back to `set_position(divider, px)`, first to last, to restore a layout:

```rust checked title="src/layout.rs"
use pushrod_widgets::split_view::SplitView;

/// Reads the divider positions to save with the application's settings.
pub fn save(view: &SplitView) -> Vec<i32> {
    view.positions()
}

/// Puts saved positions back; positions outside the panes' limits stop at the limits.
pub fn restore(view: &mut SplitView, saved: &[i32]) {
    for (divider, position) in saved.iter().enumerate() {
        view.set_position(divider, *position);
    }
}
```

## Methods

| Method | Does |
|---|---|
| `panes()` / `dividers()` | The parts' IDs, in order. Divider `n` sits between pane `n` and pane `n + 1`. |
| `positions()` | Where each divider starts. |
| `set_position(divider, px)` | Moves a divider, within the panes' limits; returns whether it moved. Emits nothing. |
| `sizes()` | Each pane's size along the split; `0` for a collapsed pane. |
| `is_collapsed(pane)` | Whether a pane is collapsed. |
| `toggle_collapse(divider)` | Collapses or restores a pane as a double-click does; returns whether anything changed. Emits nothing. |
| `set_outline_mode(bool)` / `is_outline_mode()` | Gives the split view outline mode of its own (`true`), or makes it follow the engine's drawing mode (`false`). `is_outline_mode()` is `true` only for its own outline mode. |
| `direction()` / `pane_count()` | How the panes are arranged, and how many there are. |
| `typed_parts()` | The `SplitViewParts { panes, dividers }`. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `ValueChanged { id }` | The user moved a divider (on release in outline mode), or a double-click collapsed or restored a pane; read `positions()` | `on_value_change(id, ..)` |

Resizing the split view, `set_position`, and `toggle_collapse` emit nothing. Arranging the parts emits the `PartsArranged` [engine event](../events/engine-events.md). Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

| Part | Type | Holds |
|---|---|---|
| `pane:0`, `pane:1`, ... | `Panel` | The panes, white; add widgets to them as children. |
| `divider:0`, ... | `SplitDivider` | The dividers: light gray with three dark grip dots. A style's background and foreground colors change them. |
| `outline` | `DragOutline` | The line shown while dragging in outline mode; hidden otherwise. |

## Notes

- Drawn as in the design mockup: a white area with a one-pixel black border, and 6-pixel light gray dividers with three 2-pixel grip dots in the middle.
- Widgets in a pane are placed relative to the pane. Give them [anchors](../concepts/autoresizing.md) to follow the pane's size as the divider moves.
- The split view follows the engine-wide [drawing mode](../platforms/drawing-modes.md) unless it has a mode of its own (`set_outline_mode`, or `set_drawing_mode` from the `Widget` trait).
- The example `cargo run -p pushrod-sdl2 --example split_view` is a list-and-detail window with an **Outline mode** check box.

## Design credits

Inspired by: Split views on NeXTSTEP and the Mac, paned windows in Motif, splitters in Qt and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Moving a divider from the keyboard.
