---
sidebar_position: 4
title: Drawer
description: "A collapsible side panel: a pane with a title bar on the left, right, or bottom of a work area, resized by dragging its divider, collapsed to a strip by its arrow button or an action shortcut."
---

# Drawer

`Drawer` (module `pushrod_extra_widgets::drawer`, registered as `extra.drawer`) is a collapsible side panel: the project or inspector drawer of an editor, or the sidebar of any tool. One side of it is a pane with a title bar; the rest is the **work area**, which your application fills. Drag the divider between them to resize the pane. Click the arrow in the title bar and the pane collapses to a narrow strip with the title written down it, giving the work area the room; click the strip, or press a shortcut, and it comes back at its previous width. Opening and closing slide over 180 ms with ease-out, or happen at once with [reduced motion](../concepts/animation.md#reduced-motion) on.

The drawer is a [composite widget](../guides/composite-widgets.md). It is drawn flat: a gray title bar, white pane and work area, one-pixel black borders, and a gray divider (the [split view](../widgets/split-view.md)'s divider). No bevels or shadows.

![Three steps: a Project drawer open on the left of a work area, holding a list of Forms, Strings, and Images, with an arrow button in its title bar; the drawer collapsed to a thin strip with the arrow at the top and P-r-o-j-e-c-t written down it (Collapsed); the drawer open again and dragged wider (Expanded; Resized)](/img/screenshots/drawer.png)

```text
  Drawer (composite)
   ├── "header"   DrawerHeader    the title bar; the strip while collapsed
   ├── "toggle"   GlyphButton     ← / → / ↓ / ↑, collapses and expands the drawer
   ├── "content"  any Widget      the drawer's content, given to Drawer::new
   ├── "divider"  SplitDivider    dragged to resize the drawer
   └── "work"     Panel           the work area; add your widgets to it
```

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Open: drag the divider (DrawerResized)
    Open --> Collapsed: arrow button or action (DrawerCollapsed)
    Collapsed --> Open: arrow button, strip, or action (DrawerExpanded)
```

## Creating it

```rust checked title="src/project_drawer.rs"
use pushrod::action::{Action, Shortcut};
use pushrod::engine::Engine;
use pushrod::input::{Key, Modifiers};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::drawer::{Drawer, DrawerCallbacks, DrawerSide};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The drawer's state, saved when it changes and given back the next time the window opens.
#[derive(Debug, Default)]
pub struct Saved {
    /// The drawer's width.
    pub width: u32,
    /// Whether it is collapsed.
    pub collapsed: bool,
}

/// Adds a project drawer on the left of a 600 by 400 window, restores its saved state, and
/// makes Ctrl+P collapse and expand it.
///
/// # Arguments
///
/// * `engine` - The engine to add the drawer to.
/// * `saved` - The state saved last time.
///
/// # Returns
///
/// The drawer's ID.
pub fn build(engine: &mut Engine<Saved>, saved: &Saved) -> WidgetId {
    let mut drawer = Drawer::new(DrawerSide::Left, "Project", Box::new(Panel::new()))
        .size(600, 400)
        .min_width(100);

    // Restoring posts no event.
    drawer.set_width(saved.width);
    drawer.set_collapsed(saved.collapsed);

    let drawer = engine.add_widget(drawer);
    let work = engine
        .widgets()
        .get_as::<Drawer>(drawer)
        .and_then(Drawer::work_area)
        .unwrap_or(drawer);

    engine.add_child_widget(work, Text::new("Work area").at(10, 10).size(200, 20));

    let toggle = engine.add_action(
        Action::new("Toggle project drawer").shortcut(Shortcut::new(Key::Char('p'), Modifiers::CTRL)),
    );

    engine.toggle_on_action(drawer, toggle);
    engine.on_toggle(drawer, |saved, _ui, collapsed| saved.collapsed = collapsed);
    engine.on_resize(drawer, |saved, _ui, _id, width| saved.width = width);

    drawer
}
```

| Builder | What it sets | Default |
|---|---|---|
| `Drawer::new(side, title, content)` | The side (`DrawerSide::Left`, `Right`, or `Bottom`), the title, and the content: any `Box<dyn Widget>`, filling the pane under the title bar. | (required) |
| `.size(w, h)` | The size of the whole drawer: pane, divider, and work area. | 400 × 240 |
| `.width(w)` | The pane's width (its height on the bottom side). | 160 |
| `.min_width(w)` | The smallest width dragging gives the pane. | 60 |
| `.collapsed(bool)` | Starts it as a strip. | `false` |

In a form file, `extra.drawer` takes the common properties and `side` (text: `left`, `right`, or `bottom`), `title` (text), `width` (int), and `collapsed` (bool). Any other `side` is refused when the form loads. Its content is an empty `Panel`.

## Methods

| Method | What it does |
|---|---|
| `get_width()` / `set_width(w)` | Reads or sets the pane's width (height on the bottom side), kept within its limits. While collapsed it is the width the drawer comes back to. `set_width` posts no event. |
| `is_collapsed()` / `set_collapsed(bool)` | Reads or sets the collapsed state. `set_collapsed` posts no event: use it to restore a saved state. |
| `toggle(ctx)` | Collapses or expands it from inside a widget's `handle_event`, as the arrow button does, with its events. |
| `drawer::request_toggle(ctx, id)` | Asks it to toggle from a widget inside the content, which has an event context but no access to the window. |
| `drawer::post_toggle(ui, id)` | Asks it to toggle from an application callback, such as a menu item's. |
| `engine.toggle_on_action(id, action)` | Makes an [action](../events/actions-and-keyboard-shortcuts.md) toggle it: the action's shortcut, menu items, and toolbar buttons. Do not also bind the drawer's own arrow button to the action, or a click toggles it twice. |
| `get_title()` / `set_title(text)` | Reads or changes the title. |
| `side()` | The side the pane is on. |
| `content()` / `work_area()` | The content part and the work-area `Panel`, to add widgets to. |
| `toggle_button()` / `divider()` | The arrow button and the divider parts. |
| `layout()` / `drawer::arrange(..)` | Where each part goes, for widgets that build on the drawer. While the pane slides, it is laid out open at the width shown. |
| `shown_width()` / `set_shown_width(w)` | The pane's width as shown now: the strip's while collapsed, the width while open, and the values between while it slides. It is the `shown_width` property (`drawer::SHOWN_WIDTH`) that opening and closing [animate](../concepts/animation.md). |

Every [common widget method](../widgets) works too.

## Sides

| Side | Pane | Arrow (open / collapsed) | Collapsed strip |
|---|---|---|---|
| `Left` | On the left; drag the divider right to widen it. | ← / → | A standing strip on the left; the title is written down it, one letter per line. |
| `Right` | On the right; drag the divider left to widen it. | → / ← | A standing strip on the right, the same way. |
| `Bottom` | Along the bottom; drag the divider up to make it taller. Its "width" is its height. | ↓ / ↑ | A strip along the bottom; the title is written along it. |

The pane's width stays at least `min_width`, and small enough to leave the work area 40 pixels (`MIN_WORK_AREA`).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `DrawerCollapsed { id }` / `DrawerExpanded { id }` | Collapsed or expanded by the arrow button, the strip, an action, or a toggle request | `on_toggle(id, \|state, ui, collapsed\| ..)` |
| `DrawerResized { id, width }` | The divider is dragged and the width changes | `on_resize(id, \|state, ui, id, width\| ..)` |

`DrawerCollapsed`, `DrawerExpanded`, and `DrawerResized` are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `engine.on_custom::<DrawerResized, _>(..)` receives every drawer's. With each collapse or expand the drawer also emits the standard `Toggled { id, checked }`, where `checked` is the new **collapsed** state, so the core `engine.on_toggle(drawer, ..)` callback runs for both. `on_resize` and `toggle_on_action` come from the `DrawerCallbacks` trait, implemented for `Engine`. `set_width` and `set_collapsed` emit nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its parts emit the usual engine events (the arrow button's `Clicked`).

## Notes

- **Saving and restoring:** read `get_width()` and `is_collapsed()` (or keep them from `on_resize` and `on_toggle`, as above), save them however your application saves settings, and give them back with `set_width` and `set_collapsed`.
- **Focus:** collapsing hides the content; if the focus was inside it, the focus leaves the drawer.
- **Animation:** the arrow, the strip, an action, and a toggle request slide the pane open or closed over 180 ms with ease-out, by [animating](../concepts/animation.md) `shown_width`. `is_collapsed` and the events report the new state at once; the content stays visible until a closing pane is down to the strip. Toggling again while it slides turns it back from where it is. `set_collapsed` never animates. `engine.set_reduced_motion(true)` makes it open and close at once, and `AnimationFinished` still fires.
- **Mouse:** a click anywhere on the collapsed strip expands it; a click on the open title bar does nothing (only the arrow collapses it). The divider is hidden while collapsed.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Drawer**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSDrawer and collapsible split-view sidebars, Delphi TSplitView, Qt QDockWidget, libadwaita's overlay split view. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's project, inspector, and assistant drawers use it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
