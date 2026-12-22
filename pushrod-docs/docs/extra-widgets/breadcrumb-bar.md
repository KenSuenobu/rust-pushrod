---
sidebar_position: 6
title: Breadcrumb bar
description: "A path control: a row of clickable path segments with a menu of siblings on each separator, leading segments collapsing into a … menu when the path doesn't fit."
---

# Breadcrumb bar

`BreadcrumbBar` (module `pushrod_extra_widgets::breadcrumb_bar`, registered as `extra.breadcrumb_bar`) shows a path: where the selection sits in nested layouts, a folder, a settings page, or a place in a document outline. Each segment is a flat text button, separated by right-arrow glyphs. The last segment is the current location, so it is not a link. Click a segment to go there, or click a separator to pick another item at that level.

It is drawn flat: blue links, black current location, a pressed segment inverted, and a one-pixel black box around **…**. Its menus are the standard [menus](../widgets/menu-bar-and-menus.md).

![Four steps: the path ContactDialog, Column, Row, Spacer1; Column clicked and inverted (SegmentActivated(1)); a separator's menu listing Row, Buttons, and Footer (SiblingChosen); and a narrow bar showing a … button, Row, and Spacer1](/img/screenshots/breadcrumb-bar.png)

```text
  BreadcrumbBar (composite)
   └── "menu"   Menu   the separator menus and the "…" menu
```

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Closed: segment clicked (SegmentActivated)
    Closed --> Menu: separator or … pressed, or Down
    Menu --> Closed: sibling chosen (SiblingChosen)
    Menu --> Closed: hidden segment chosen (SegmentActivated)
    Menu --> Closed: Escape, or a press outside
```

## Creating it

The bar never changes its own path. Your application answers an event by calling `set_segments`, then gives each level its items again.

```rust checked title="src/path_bar.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, BreadcrumbBarCallbacks};

/// The items that can stand at the third level.
const ROWS: [&str; 3] = ["Row", "Buttons", "Footer"];

/// The path to the selected widget, outermost first.
#[derive(Debug, Default)]
pub struct Selection {
    /// The names along the path.
    pub path: Vec<String>,
}

/// Adds a breadcrumb bar for a selection, and keeps the two in step.
///
/// # Arguments
///
/// * `engine` - The engine to add the bar to.
/// * `selection` - The selection to show first.
///
/// # Returns
///
/// The bar's ID.
pub fn build(engine: &mut Engine<Selection>, selection: &Selection) -> WidgetId {
    let bar = engine.add_widget(
        BreadcrumbBar::new(selection.path.clone())
            .siblings(2, ROWS)
            .at(10, 10)
            .size(400, 24),
    );

    // A segment was activated: cut the path there.
    engine.on_segment_activate(bar, |selection, ui, id, index| {
        selection.path.truncate(index + 1);

        if let Some(bar) = ui.get_mut::<BreadcrumbBar>(id) {
            bar.set_segments(selection.path.clone());
            bar.set_siblings(2, ROWS);
        }
    });

    // Another item was chosen at a level: the path now ends there.
    engine.on_sibling_choose(bar, |selection, ui, id, level, item| {
        let Some(name) = ROWS.get(item) else {
            return;
        };

        selection.path.truncate(level);
        selection.path.push((*name).to_string());

        if let Some(bar) = ui.get_mut::<BreadcrumbBar>(id) {
            bar.set_segments(selection.path.clone());
            bar.set_siblings(2, ROWS);
        }
    });

    bar
}
```

| Builder | What it sets | Default |
|---|---|---|
| `BreadcrumbBar::new(segments)` | The path, outermost first. | (required) |
| `.siblings(level, items)` | The items listed by the separator before the segment at `level`. | none |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. The path is centered in a taller bar. | 400 × 24 |

In a form file, `extra.breadcrumb_bar` takes the common properties and `segments` (text: one segment per line, outermost first). Set the siblings from code.

## Methods

| Method | What it does |
|---|---|
| `get_segments()` / `set_segments(segments)` | Reads or replaces the path. Replacing it forgets every level's siblings, closes an open menu, and moves the keyboard to the new current location. |
| `get_siblings(level)` / `set_siblings(level, items)` | Reads or sets a level's items. A level with no items opens no menu; a level past the end of the path is ignored. Setting a level's items while its menu is open closes the menu. |
| `cursor()` | What the keyboard is on: `Crumb::Segment(index)` or `Crumb::Overflow`. |
| `layout()` / `breadcrumb_bar::arrange(..)` | Where each segment, separator, and the … button is. |
| `menu()` | The menu part. |

Every [common widget method](../widgets) works too. A `foreground`, `background`, or `font` set with `set_style` replaces the labels' colors, the bar's fill, or the font.

## Collapsing

When the path doesn't fit, as few leading segments as possible move into the **…** button, whose menu lists them. The last segment is always shown; if even it is too wide, it is cut short with an ellipsis.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a segment | `SegmentActivated`. The current location does nothing. |
| Click a separator | Opens the menu of the level after it; click it again to close. |
| Click **…** | Opens the menu of collapsed segments. |
| Left / Right | Moves between the segments and the **…** button. |
| Return or Space | Activates the segment, or opens the **…** menu. |
| Down | Opens the menu of the segment's level. In a menu, Up and Down move, Return chooses, and Escape closes. |

The path and the arrow keys are mirrored in a [right-to-left](../concepts/right-to-left.md) interface.

A screen reader hears a group named "Path" followed by the whole path, with the segment the keyboard is on (or "…") as its value.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `SegmentActivated { id, index }` | A segment is clicked, activated with the keyboard, or chosen from the … menu | `on_segment_activate(id, \|state, ui, id, index\| ..)` |
| `SiblingChosen { id, level, item }` | An item is chosen from a separator menu | `on_sibling_choose(id, \|state, ui, id, level, item\| ..)` |

Both are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `level` is the position of the segment after the separator, and `item` the position in that level's list. The callbacks come from the `BreadcrumbBarCallbacks` trait, implemented for `Engine`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its menu emits the usual engine events (`MenuOpened`, `MenuClosed`). The menu's items are check items, which is how the bar learns the choice, so a choice also emits `Toggled` and `Triggered` for the item.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Breadcrumb Bar**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSPathControl, KDE KUrlNavigator, the GTK file chooser's path bar, Windows Explorer's address bar. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's designer uses it to show where the selection sits: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
