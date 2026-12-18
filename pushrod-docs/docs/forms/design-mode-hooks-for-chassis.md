---
sidebar_position: 9
title: Design-mode hooks for Chassis
description: Select, move, resize, reparent, and edit a form's widgets without the widgets reacting, with every change undoable.
---

# Design-mode hooks for Chassis

A form designer shows a real form and lets you click and drag its widgets, but a click must select a button, not press it. **Design mode** is the part of Pushrod that makes this possible. Chassis is built on it, and any application can use it.

Design mode covers **one widget and its descendants**: the form being designed. The rest of the window (the designer's own palette, inspector, and menus) keeps working as usual.

![A form in design mode: the Design mode check box is ticked, and the OK button has a black outline with eight square handles around it; the status line reads Selected: 1 widget(s)](/img/screenshots/design-mode.png)

```mermaid
flowchart TD
    I["Input event"] --> D{"Target in the<br/>designed form?"}
    D -- "yes" --> E["Design mode: select, move, resize.<br/>No widget receives the event"]
    D -- "no" --> F["Event filters, then<br/>capture, target, bubble"]
    E --> U["Edit applied, recorded<br/>on the undo stack"]
    U --> C["DesignChanged"]
```

## Turning it on and off

`Engine::set_design_mode(Some(DesignMode::new(form)))` starts designing the widget `form`. `Engine::set_design_mode(None)` goes back to run mode. Both are also on the [`Ui` handle](../guides/handling-events.md#the-ui-handle), so a callback can switch.

```rust checked title="src/main.rs"
use pushrod::design::DesignMode;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::root_widget::RootWidget;

fn main() {
    let mut engine: Engine<()> = Engine::new(size(320, 200), 30);

    // Any widget can be the form; here it is a plain 200 by 150 area with one child.
    let form = engine.add_widget(RootWidget::new(size(200, 150)));
    let label = engine.add_child_widget(form, RootWidget::new(size(60, 20)));

    engine
        .set_design_mode(Some(DesignMode::new(form)))
        .expect("the form exists");

    // `dispatch` routes input as the run loop does, without a window.
    // In design mode a press selects the label; the label never hears about it.
    engine.dispatch(
        InputEvent::MouseDown {
            position: point(10, 10),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut (),
    );

    assert_eq!(engine.widgets().design_selection(), &[label]);

    // Back to run mode: the selection goes, and the widgets behave again.
    engine.set_design_mode(None).expect("always possible");
    assert!(engine.widgets().design_selection().is_empty());
}
```

```mermaid
stateDiagram-v2
    [*] --> Run
    Run --> Design: set_design_mode with a DesignMode
    Design --> Run: set_design_mode with None
    Design --> Design: select, move, resize, edit
```

Turning design mode off restores everything. The widgets were never disabled or changed, only shielded from input, so no state has to be put back.

## No widget reacts

While a form is designed:

- **Its input is swallowed.** Design mode is an [event filter](../events/event-filters.md) that runs before the filters you install. It takes every pointer, wheel, touch, key, and text event whose target is in the form. Each is reported as `EventFiltered` with the filter ID `pushrod::design::DESIGN_FILTER`.
- **Its widgets are inert.** `WidgetCache::is_inert(id)` is `true` for them, as it is for widgets behind a [modal dialog](./modal-dialogs.md). They take no keyboard focus (Tab skips the form, and `set_focus` returns `false`), show no hovered or pressed look, answer no mnemonic and no accessibility action, and show the arrow pointer.
- **Focus, hover, and mouse capture leave the form** when design mode starts.

`WidgetCache::in_design_mode(id)` tells you whether a widget is in the designed form.

[Action shortcuts](../events/actions-and-keyboard-shortcuts.md) such as Ctrl+Z still run, so Undo works while designing. Your own code still changes the widgets: setting a property, a timer callback, and an animation all work. Design mode shields the form from the user, not from the application.

## Hit testing

`WidgetCache::design_hit(x, y)` returns the widget of the form at a point in the window, or `None` outside the form.

| Case | `design_hit` returns |
|---|---|
| A disabled widget | The widget. Input routing would skip it; a designer must be able to select it. |
| A part of a [composite](../guides/composite-widgets.md) (a scroll bar's arrow) | The composite. Parts are not separately selectable. |
| An empty area of the form | The form's root. |
| A hidden widget | Whatever is visible at that point. |
| A point covered by a widget that is not in the form | `None`. |

## Selecting, moving, and resizing

| The user | What happens |
|---|---|
| **Presses a widget** | It becomes the selection. |
| **Shift-presses a widget** | It is added to the selection, or taken out if it was selected. |
| **Drags a selected widget** | The selection moves. A dotted outline follows the pointer; the widgets move on release. A selected widget inside another selected widget moves with it. Of several selected widgets, those a row or column places stay where the layout put them. |
| **Drags one of the eight handles** | The widget is resized from that edge or corner, never smaller than 4 by 4 pixels. |
| **Drags on the form's empty space** | A dotted selection rectangle follows the pointer, and every widget wholly inside it is selected (the outermost ones: a widget inside another one that is enclosed moves with it). With Shift held at the press, they are added to the selection there was. The rectangle never moves or resizes anything, so it works in selection-only mode too. |
| **Drops one widget over another container** | The widget moves into that container (it is reparented). |
| **Drags a child of a row or column** | The child changes place among its siblings; the layout arranges them again. A row in a right-to-left container counts from the right. |

The form's root can be selected and resized by its handles, but dragging it does not move it: the designer decides where the form sits.

Nothing is repainted while a drag is in progress. The outline, like the selection, is drawn over the finished frame, and the change is made once, on release.

### Following the drawing mode

`DesignMode::new(form).follow_drawing_mode()` makes moving and resizing follow the [drawing mode](../platforms/drawing-modes.md). While the mode is **live** (the default), the dragged widgets themselves follow the pointer and no outline is drawn; while it is **outline**, the dotted outline does, as above. Either way the change is still made, and recorded as one undo step, on release; a drag cut short (design mode turned off mid-drag) puts the widgets back. Widgets that a layout places always show the outline. `DesignMode::follows_drawing_mode()` reports the setting. Chassis turns it on.

```rust
engine.set_design_mode(Some(DesignMode::new(form).follow_drawing_mode()))?;
```

![The OK button halfway through a move: a dotted outline below the button shows where it will go, a gray vertical guide runs along the shared left edge, and a gray horizontal guide runs along the shared bottom edge](/img/screenshots/design-mode-drag.png)

### Selection only

`DesignMode::new(form).selection_only()` keeps the selection but turns moving and resizing off: a press still selects (and Shift-press adds or removes), but dragging a widget or a handle changes nothing, records no undo step, and posts no `DesignChanged`. Use it in a designer that cannot yet save what the pointer does, so the form never drifts from its resource file. `DesignMode::is_editable()` reports the setting.

```rust
engine.set_design_mode(Some(DesignMode::new(form).selection_only()))?;
```

### Snapping and alignment guides

A moved widget snaps when its left edge, center, or right edge comes within 4 pixels of a sibling's or of its container's, and the same from top to bottom. A gray, dotted **alignment guide** shows each line it snapped to. Change the distance with `DesignMode::new(form).with_snap_distance(8)`; `0` turns snapping to neighbors and the guides off. Nothing snaps inside a container that has a layout, because the layout places its children.

Add a grid with `with_grid`: along an axis where no edge or center is near enough, the moved widget's upper left-hand corner snaps to the nearest grid point of its container. Neighbors win over the grid. `pushrod::design::snap_to_grid(value, grid)` does the rounding.

```rust
engine.set_design_mode(Some(DesignMode::new(form).with_grid(8)))?;
```

**Holding Alt while dragging turns all snapping off**, grid included; the widget follows the pointer pixel for pixel until Alt is let go. `WidgetCache::held_modifiers()` tells a designer which modifier keys are held, so it can do the same for its own drags.

A designer that drags something Pushrod does not (a new widget from its palette, say) can show its own guides on the same overlay with `WidgetCache::show_design_guides(guides)`, and clear them with an empty list. `pushrod::design::snap_axis` finds the alignment, and `pushrod::design::guide_dots` gives the dots a guide is drawn with.

```mermaid
flowchart LR
    move[Pointer moves a widget] --> alt{Alt held?}
    alt -->|yes| raw[Where the pointer puts it]
    alt -->|no| near{Edge or center within the snap distance?}
    near -->|yes| neighbor[Snap to it, dotted guide]
    near -->|no| grid[Snap the corner to the grid]
```

### Containers

A dragged widget can be dropped into a **container**. The form's root, every widget with a [layout](../layouts/row-and-column.md), and every widget that already has children of its own are containers. An empty panel or group box looks like any other widget to Pushrod, so mark it:

```rust
engine.widgets().set_design_container(panel, true);
```

`WidgetCache::is_design_container(id)` reports the result.

### Driving the selection yourself

A designer with a widget tree or a rubber band sets the selection directly:

| Call | Does |
|---|---|
| `WidgetCache::design_selection()` | The selected widgets, in the order selected. |
| `WidgetCache::set_design_selection(&[ids])` | Replaces the selection. Widgets outside the form and composite parts are left out. |
| `WidgetCache::design_handle_at(x, y)` | The selected widget and the `Handle` at a point, if any. A handle that a menu, a pop-up, a dialog, or a widget after the form covers is not found. |
| `WidgetCache::design_drag_outline()` | Where a drag in progress would put the pressed widget. |
| `WidgetCache::design_marquee_rect()` | The selection rectangle being drawn from the form's empty space, if any. |
| `WidgetCache::design_enclosed(rect)` | The widgets of the form wholly inside a rectangle, as the selection rectangle selects them. |
| `WidgetCache::design_guides()` | The alignment guides shown, as one-pixel-wide rectangles. |
| `WidgetCache::show_design_guides(guides)` | Shows the designer's own alignment guides while no move or resize is in progress. |

## Edits and undo

Every change design mode makes is a `DesignEdit`: a value that records the state before and after. A `DesignEdit` is a `Command` of the [undo stack](../concepts/undo-and-redo-command-stack.md), so:

- the edits the **pointer** makes are recorded on the engine's undo stack for you, one step per drag;
- the edits **your designer** makes (a value typed into an inspector, a layout chosen from a menu) are built with a constructor and pushed with `push_command`.

```rust checked title="src/main.rs"
use pushrod::design::{DesignEdit, DesignMode};
use pushrod::engine::Engine;
use pushrod::form::LayoutSpec;
use pushrod::geometry::{point, size};
use pushrod::layout::{Align, Alignment, LayoutParams, Margin};
use pushrod::root_widget::RootWidget;

fn main() {
    let mut engine: Engine<()> = Engine::new(size(320, 200), 30);
    let form = engine.add_widget(RootWidget::new(size(200, 150)));
    let label = engine.add_child_widget(form, RootWidget::new(size(60, 20)));

    engine
        .set_design_mode(Some(DesignMode::new(form)))
        .expect("the form exists");

    // An inspector moves the label: one undoable step.
    let edit = DesignEdit::move_to(engine.widgets(), label, point(40, 30)).expect("label exists");

    engine.push_command(edit, &mut ());
    assert_eq!(engine.widgets().get(label).unwrap().get_origin(), point(40, 30));

    // The form gets a row layout with 6 pixels between children and a 10-pixel margin.
    let row = LayoutSpec::new(2, vec![6, 10]);
    let edit = DesignEdit::layout(engine.widgets(), form, row).expect("form exists");

    engine.push_command(edit, &mut ());
    assert!(engine.widgets().get(form).unwrap().has_layout());

    // The label takes the spare space in the row.
    let params = LayoutParams {
        stretch: 1,
        alignment: Alignment::new(Align::Fill, Align::Center),
        margin: Margin::all(0),
    };
    let edit = DesignEdit::layout_params(engine.widgets(), label, params).expect("label exists");

    engine.push_command(edit, &mut ());

    // Undo takes the three edits back, newest first.
    assert!(engine.undo(&mut ()));
    assert!(engine.undo(&mut ()));
    assert!(!engine.widgets().get(form).unwrap().has_layout());
    assert!(engine.undo(&mut ()));
    assert_eq!(engine.widgets().get(label).unwrap().get_origin(), point(0, 0));
}
```

| Constructor | The edit |
|---|---|
| `DesignEdit::move_to(widgets, id, origin)` | Moves the widget within its parent. |
| `DesignEdit::resize(widgets, id, size)` | Resizes it, keeping its origin. |
| `DesignEdit::geometry(widgets, id, rect)` | Sets origin and size together. |
| `DesignEdit::reparent(widgets, id, parent, index, origin)` | Moves it, with its descendants, to another parent; `index` `None` puts it on top. |
| `DesignEdit::restack(widgets, id, index)` | Moves it among its siblings, which reorders a row or column. |
| `DesignEdit::property(widgets, id, name, value)` | Sets a [property](./property-introspection.md). |
| `DesignEdit::layout(widgets, id, spec)` | Chooses the container's layout, or changes its spacing and margin. |
| `DesignEdit::layout_params(widgets, id, params)` | Sets the widget's stretch, alignment, and margin in its container's layout. |
| `DesignEdit::Group(edits)` | Several edits as one undo step. |

Each constructor reads the "before" state from the widget tree and returns an error for a widget that does not exist or a change that cannot be made (moving a composite's part out of its composite, a property the widget does not have). The edit is not applied until you push it.

### Editing layouts

A layout is described the way a [form file](./form-file-format.md) stores it, as a `LayoutSpec` of a kind and its parameters:

| `kind` | Layout | `params` |
|---|---|---|
| `0` | None: children keep the places they have | none |
| `1` | [Column](../layouts/row-and-column.md) | spacing, margin |
| `2` | [Row](../layouts/row-and-column.md) | spacing, margin |

`DesignEdit::layout` refuses a container whose present layout cannot be described this way (a layout manager of your own), because the edit could not be undone.

A layout moves and may resize the container's children. The edit records each child's origin and size when it is built, and **undo puts every child back** where it was. `DesignEdit::reparent` does the same for the moved widget's size, which a layout in the new container may change.

Applying an edit whose `LayoutSpec` is rejected (an unknown kind, a negative spacing or margin) returns an error and **leaves the container's layout as it was**.

To move a child between rows or columns, drag it (the pointer builds a reparent or restack edit), or build the same edit with `DesignEdit::reparent` and an `index`.

### Without an engine

`WidgetCache::apply_design_edit(&edit)` applies an edit directly, and `edit.inverted()` is the edit that takes it back. A `WidgetCache` driven without an `Engine` collects the pointer's edits itself with `WidgetCache::take_design_edits()`.

Edits work in run mode too, so an undo after leaving design mode still takes the edit back.

## The overlay

The selection outline (2 pixels, 3 pixels outside the widget), the eight 6-pixel handles, the dotted drag outline, the dotted selection rectangle, and the alignment guides are drawn **over the composed frame, right after the form's widgets**. Whatever is drawn after the form covers them: an open menu or pop-up, a modal dialog, and a widget that follows the form, such as a palette beside it. A press on a covered handle goes to what covers it, and the pointer keeps that widget's shape. No widget's texture is repainted for them, so selecting and dragging cost a frame composed from cached textures and nothing more (see [Drawing](../concepts/drawing.md)).

Over a handle, and during a resize, the pointer shows the resize shape for that direction; during a move it shows the move shape (see [Pointer shapes](../events/pointer-shapes.md)).

## Engine events

| Engine event | Emitted when |
|---|---|
| `DesignModeChanged { root }` | Design mode started on the form `root`, changed its settings, or ended (`root: None`). |
| `DesignSelectionChanged { selection }` | The selection changed, by a press or by `set_design_selection`. |
| `DesignChanged { id, kind }` | A `DesignEdit` was applied to the widget `id`: by the pointer, by your code, or by an undo or redo. `kind` is `Moved`, `Resized`, `Reparented`, `Restacked`, `Property`, `Layout`, or `LayoutParams`. A group reports one event per widget. |
| `DesignActivated { id }` | The user double-clicked the widget `id` without dragging it: the composite for one of its parts, or the form's root for its background. Chassis opens the widget's default handler. |
| `EventFiltered { filter: DESIGN_FILTER, target, kind }` | Design mode swallowed an input event meant for `target`. |

The tree and undo events of the underlying actions are emitted as well: `WidgetReparented`, `WidgetRestacked`, `PropertyChanged`, `UndoStackChanged`, `CommandUndone`, and `CommandRedone`. See [Engine events](../events/engine-events.md).

## Try it

- **Run `cargo run -p pushrod-sdl2 --example design_mode`**, a minimal designer in one file. **Tick Design mode**, **click OK** to select it, **drag it**, **drag a handle**, **drop it on the white box**, then **press Ctrl+Z** to take each step back.
- In the [Showcase](../guides/showcase.md), **open the Design Mode page** (under Forms and resources). Its form snaps to an 8-pixel grid: **drag a widget** slowly and watch it jump to the grid, or line up with another widget's edge behind a dotted guide; **hold Alt** while dragging and it follows the pointer pixel for pixel.

## Limits

- One form is designed at a time, in one window.
- A drag moves widgets within their own parents when several are selected; only a single widget can be dropped into another container.
- The drop position in a row follows the pointer from left to right; in a right-to-left row the order is the mirror of what the pointer suggests.
- Keys aimed at the form are swallowed and do nothing. A designer adds its own keys (Delete, the arrow keys) as [actions](../events/actions-and-keyboard-shortcuts.md).
