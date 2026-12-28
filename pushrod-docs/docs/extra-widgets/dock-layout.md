---
sidebar_position: 9.93
title: Dock layout
description: "Tabbed panes around a central area that the user can move to any side, group as tabs, float, hide, and close, with the layout remembered by pane name."
---

# Dock layout

`DockLayout` (module `pushrod_extra_widgets::dock_layout`, registered as `extra.dock_layout`) holds **panes the user can arrange**, as in an editor or an IDE: group them as tabs, move them to another side, or pull one out to float. A [split view](../widgets/split-view.md) and a [drawer](drawer.md) are arranged by the application; a dock layout is arranged by the user, and remembers how.

![Three steps: Project and Outline tabbed together on the left, main.rs in the center, Output below; dragging the Output tab shows five drop guides and a dithered preview on the right (DockPreview(right)); Output pulled out into a frame of its own (PaneFloated)](/img/screenshots/dock-layout.png)

The layout has five **areas**: left, right, top, bottom, and the center. Left and right take the whole height; top and bottom lie between them; the center takes the room that is left. Each area that has panes shows them as one group of tabs.

- **Click a tab** to show its pane. A pane made with `closable(true)` has a × that closes it.
- **Drag a tab** and five drop guides appear in the center area: left, right, top, bottom, and center. Over a guide, a dithered preview shows where the pane will land. Release there and the pane moves to that area, as the last tab of its group. Releasing on another group's strip of tabs adds the pane to that group.
- **Release outside the layout** and the pane floats: it is shown in a frame with a title bar, above the window's other widgets, and is not clipped by the layout. Drag the title bar to move the frame, or onto a guide to dock the pane again. Double-click the title bar to send the pane back to the area it came from. That area keeps its place in the layout while the pane floats.
- **Drag the gap** between two areas to resize the side area.
- **Context menu** (right-click a tab, a long press, the Menu key, or Shift+F10): **Dock Left**, **Dock Right**, **Dock Top**, **Dock Bottom**, **Dock in Center**, **Float**, **Hide**, and **Close** (off unless the pane is closable), followed by one **Show** item for each hidden pane.
- **Hide and close:** a hidden pane is out of sight but listed in the menu, where the user shows it again. A closed pane comes back only when the application calls `show_pane`.

## Keyboard

Every pane can be reached and moved without a mouse.

| Key | What it does |
|---|---|
| Ctrl+Tab, Ctrl+Shift+Tab | The next or previous pane, from the layout or from anything inside a pane: left, top, center, bottom, right, then the floating panes |
| Left, Right | The previous or next tab of the group (while the layout has the focus) |
| Return, Down | Moves the focus into the pane, to its first widget that takes the focus |
| Ctrl+Shift+Left, Right, Up, Down | Docks the pane on that side |
| Ctrl+Shift+Home | Docks the pane in the center |
| Menu, Shift+F10 | Opens the pane's menu: every move, Float, Hide, Close, and the hidden panes |

The pane the keyboard acts on has a dotted outline in its tab, or in its title bar when it floats.

```mermaid
stateDiagram-v2
    [*] --> Docked
    Docked --> Docked: drop on a guide or a strip (PaneMoved)
    Docked --> Floating: drop outside the layout (PaneFloated)
    Floating --> Docked: drop on a guide, or double-click the title (PaneMoved)
    Docked --> Hidden: Hide (PaneHidden)
    Floating --> Hidden: Hide (PaneHidden)
    Hidden --> Docked: Show (PaneRestored)
    Docked --> Closed: × or Close (PaneClosed)
    Floating --> Closed: Close (PaneClosed)
    Closed --> Docked: show_pane
```

## Creating it

A `Pane` has a **name**, which never changes and is never shown, and a **title**, the text on its tab. Add the panes before the layout is added to a window; each gets a panel, `content(pane)`, for the application's widgets.

```rust checked title="src/workbench.rs"
use pushrod::engine::Engine;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dock_layout::{DockArea, DockLayout, DockLayoutCallbacks, Pane};
use pushrod_widgets::text::Text;

/// What the workbench knows about its panes.
#[derive(Debug, Default)]
pub struct Workbench {
    /// The last thing the user did to a pane.
    pub last: String,
}

/// Adds a dock layout with a project tree and an outline on the left, an editor in the
/// center, and the build output below it.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
///
/// # Returns
///
/// The layout's ID.
pub fn build(engine: &mut Engine<Workbench>) -> WidgetId {
    let mut dock = DockLayout::new()
        .at(12, 12)
        .size(460, 260)
        .pane(Pane::new("project", "Project").area(DockArea::Left))
        .pane(Pane::new("outline", "Outline").area(DockArea::Left))
        .pane(Pane::new("editor", "main.rs").closable(true))
        .pane(Pane::new("output", "Output").area(DockArea::Bottom));

    // Named, so the engine remembers where the panes are.
    dock.set_name(Some("workbench"));

    let id = engine.add_widget(dock);

    // Each pane has a panel for its widgets.
    let output = engine
        .widgets()
        .get_as::<DockLayout>(id)
        .and_then(|dock| dock.content(3));

    if let Some(output) = output {
        engine.add_child_widget(output, Text::new("Finished in 0.4 s").at(6, 6).size(200, 18));
    }

    engine.on_pane_move(id, |workbench, _ui, _id, pane, to| {
        workbench.last = format!("pane {pane} moved to {to:?}");
    });
    engine.on_pane_close(id, |workbench, _ui, _id, pane| {
        workbench.last = format!("pane {pane} closed");
    });
    id
}
```

## The layout is remembered

`DockLayout` implements `Persist`, so the engine's [remembered state](../guides/remembering-state.md) covers it: give the layout a name with `set_name`, and an application that has called `Engine::set_application_name` saves the layout when it closes and restores it at the next launch.

What is saved is keyed by **pane name**: each pane's place (docked, floating, hidden, or closed), its area, its position among the tabs, whether it is the tab shown, and its floating frame; and the side areas' sizes. A pane the saved state does not name (one added in a newer version of the application) stays where the application put it; a name the layout no longer has is skipped.

## Floating in a window of its own

The layout draws a floating pane's frame itself, so floating works on every backend, including the web. An application with [several windows](../concepts/multiple-windows.md) can show a floated pane in an operating-system window instead. A window has its own engine and its own widgets, so the application builds the pane's content there:

```rust title="src/workbench.rs"
engine.on_pane_float(id, |_workbench, ui, id, pane| {
    // Take the pane out of the layout's own frame...
    if let Some(dock) = ui.get_mut::<DockLayout>(id) {
        dock.hide_pane(pane);
    }

    // ...and show it in a window. Call `dock_pane` when that window closes.
    let window = output_window();

    ui.app().open_window(window, WindowOptions::new("Output", size(320, 200)));
});
```

## Reading and changing the layout

Panes are numbered in the order they were added, the first being 0. The methods change the layout without posting an event: only what the user does is reported.

| Method | What it does |
|---|---|
| `new()` and `.pane(Pane)` | an empty layout, 460 by 260, and a pane added to it; a second pane with a name in use is not added |
| `Pane::new(name, title)`, `.area(DockArea)`, `.closable(bool)` | a pane docked in the center, the area it starts in, and whether its tab has a × |
| `pane_count()`, `pane_index(name)`, `pane_name(pane)`, `pane_title(pane)` | the panes |
| `set_pane_title(pane, title)` | retitles a pane, for example to the file it shows |
| `place(pane)` | where a pane is: `Docked(area)`, `Floating`, `Hidden`, or `Closed` |
| `content(pane)` | the panel for the pane's widgets |
| `docked(area)` and `active(area)` | the panes docked in an area, in tab order, and the one shown |
| `activate(pane)` | shows a docked pane's tab and makes the pane the one the keyboard acts on |
| `dock_pane(pane, area)` | docks a pane, wherever it is, as the last and active tab of an area |
| `float_pane(pane)`, `float_rect(pane)`, `set_float_rect(pane, rect)` | floats a pane, and where its frame is, relative to the layout |
| `hide_pane(pane)`, `close_pane(pane)`, `show_pane(pane)`, `hidden_panes()` | hiding, closing, and showing again |
| `get_area_size(area)`, `set_area_size(area, pixels)`, `.area_size(area, pixels)` | the width of left and right, the height of top and bottom (at least 40) |
| `tab_rect(pane)` | where a docked pane's tab is drawn, to place a popover beside it |
| `menu()` | the menu part |

When registered by name, `extra.dock_layout` takes `panes` (text, one pane per line: an area, a name, a colon, and the title, such as `left project: Project`) and `closable` (text, the names of the panes with a ×, separated by commas).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PaneMoved { id, pane, to }` | A pane is docked in another area: dropped on a guide or a strip, or moved from the menu or the keyboard | `on_pane_move(id, ..)` |
| `PaneFloated { id, pane }` | A pane is pulled out, or floated from the menu | `on_pane_float(id, ..)` |
| `PaneClosed { id, pane }` | A pane is closed: its ×, or Close in the menu | `on_pane_close(id, ..)` |
| `DockPreview { id, target }` | A dragged pane comes over a drop guide | (none) |
| `PaneActivated { id, pane }` | A pane is chosen: its tab is clicked, or the keyboard reaches it | (none) |
| `PaneHidden { id, pane }` | A pane is hidden from the menu | (none) |
| `PaneRestored { id, pane }` | A hidden pane is shown again from the menu | (none) |

All are [custom events](../events/custom-events.md); the three callbacks come from the `DockLayoutCallbacks` trait, implemented for `Engine`, and the others are received with `Engine::on_custom`. Each comes after the change: the layout has already moved, floated, or closed the pane.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Parts

`pane:0`, `pane:1`, and so on (each pane's panel), `frame:0` and so on (the frames of the floating panes), `guide:0` to `guide:4` (the drop guides for left, right, top, bottom, and center), `preview` (the dithered preview), `ghost` (the tab that follows the pointer), and `menu`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Dock Layout**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt dock widgets, Visual Studio and JetBrains tool windows, Delphi docking. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
