---
sidebar_position: 6
title: Tool palette
description: "A compact grid or list of small picture buttons: one selected at a time like a tool box, each click running an action, or each item dragged out onto a form, with names as tooltips."
---

# Tool palette

`ToolPalette` (module `pushrod_extra_widgets::tool_palette`, registered as `extra.tool_palette`) is a compact grid of small picture buttons, one selected at a time, with the names shown as tooltips: the tool box of a paint program, a row of color swatches, or Chassis's widget palette. Each item is a name and an icon: an image file, drawn like an [image button](../widgets/image-button.md)'s picture, a short text such as `A`, or a color. Items can sit under **group header rows**.

It is drawn flat, by the palette itself: white cells with one-pixel black lines, gray header rows, and the selected item inverted (black, its icon white). No bevels or shadows.

![Five steps: a two-column tool box with the arrow selected; the rectangle clicked and selected (SelectionChanged(3)); the name Pencil shown as a tooltip; the same tools under a Shapes header in four columns, reflowed wider; and a Basic list of Label, Button, Check Box, and Text Field in Drag mode, with Button selected and a dotted outline following the pointer (DragStarted)](/img/screenshots/tool-palette.png)

| Layout | What it shows |
|---|---|
| `ToolLayout::Grid { columns }` | Square cells, icons only; each item's name is its tooltip. The grid **reflows**: it shows as many columns as the palette's width holds, and `columns` is only the width a new palette starts at. |
| `ToolLayout::List` | One item per row: its icon, then its name. No tooltips, since the names show. |

| Mode | What pressing an item does |
|---|---|
| `ToolMode::Select` | Selects it; it stays inverted until another is selected, like the tools of a tool box. |
| `ToolMode::Click` | Activates it on release, if the pointer is still over it; nothing stays selected. |
| `ToolMode::Drag` | Selects it; moving the pointer a few pixels drags it out of the palette with [drag and drop](../events/drag-and-drop-within-the-application.md), carrying a `ToolDrag` payload. |

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: press on an item (Select, Drag: ToolSelectionChanged)
    Pressed --> Idle: release (Click: ToolActivated if still over the item)
    Pressed --> Dragging: Drag mode, the pointer moves (ToolDragStarted)
    Dragging --> Idle: drop on a target, or Escape
    Idle --> Idle: arrow keys move the outline; Space or Return activates
```

## Creating it

```rust checked title="src/tool_box.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tool_palette::{
    ToolItem, ToolLayout, ToolMode, ToolPalette, ToolPaletteCallbacks,
};

/// The drawing tool in use.
#[derive(Debug, Default)]
pub struct Paint {
    /// The index of the tool selected in the tool box.
    pub tool: usize,
}

/// Adds a two-column tool box at the top left of the window, with the arrow selected.
///
/// # Arguments
///
/// * `engine` - The engine to add the tool box to.
///
/// # Returns
///
/// The tool box's ID.
pub fn build(engine: &mut Engine<Paint>) -> WidgetId {
    let mut tools = ToolPalette::new()
        .layout(ToolLayout::Grid { columns: 2 })
        .mode(ToolMode::Select)
        .at(10, 10)
        .item(ToolItem::new("Arrow", "icons/arrow.png"))
        .item(ToolItem::new("Pencil", "icons/pencil.png"))
        .item(ToolItem::new("Rectangle", "icons/rectangle.png"))
        .item(ToolItem::new("Ellipse", "icons/ellipse.png"))
        .item(ToolItem::text("Text", "A"))
        .item(ToolItem::text("Label", "Ab"));

    tools.set_selected(Some(0));

    let tools = engine.add_widget(tools);

    engine.on_tool_selected(tools, |paint, _ui, _id, index| paint.tool = index);
    tools
}
```

Turn tooltips on once for the window (`engine.enable_tooltips()`) to see the names in a grid.

| Builder | What it sets | Default |
|---|---|---|
| `ToolPalette::new()` | An empty palette. | |
| `.layout(layout)` | `ToolLayout::Grid { columns }` or `ToolLayout::List`. | `Grid { columns: 2 }` |
| `.mode(mode)` | `ToolMode::Select`, `Click`, or `Drag`. | `Select` |
| `.cell_size(px)` | The side of a grid cell (at least 8). | 30 |
| `.row_height(px)` | The height of a row in the list layout (at least 8). | 26 |
| `.lines(on)` | Whether cells and list rows have one-pixel lines around them. `false` lays a list flat on its background, like a list view's rows (Chassis's widget palette); header rows keep their lines. | `true` |
| `.item(item)` | Adds an item: `ToolItem::new(name, image_path)`, `ToolItem::text(name, glyph)`, or `ToolItem::color(name, color)`. | |
| `.group(name)` | Starts a group: a header row, followed by the items added after it. | |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size. Without it the palette keeps the size of its content: `columns` cells wide (140 pixels for a list) and as tall as its rows. | fits its content |

Draw image icons black on a transparent background (16 by 16 pixels suits the default cell), so they turn white on a selected item. A color in a grid is not inverted, which would change it: a selected one gets a thick frame, as in the [color picker](color-picker.md).

In a form file, `extra.tool_palette` takes the common properties and `layout` (text: `grid` or `list`), `columns` (int), `cell_size` (int), and `mode` (text: `select`, `click`, or `drag`). Any other `layout` or `mode` is refused when the form loads. The application adds the items.

## Methods

| Method | What it does |
|---|---|
| `add_item(item)` / `add_group(name)` / `clear()` | Adds an item (returning its index) or a group header, or removes everything. |
| `len()` / `is_empty()` / `items()` / `get_item(index)` / `groups()` | Read the items and group names. `index` counts items in the order added, headers not included. |
| `selected()` / `set_selected(Some(index))` | Reads or sets the selected item. Setting it posts no event; Click mode has no selection. |
| `cursor()` | The item the keyboard outline is on. |
| `set_filter(text)` / `filter()` | Shows only the items whose name contains `text`, ignoring case; an empty text shows them all. A group whose items are all hidden loses its header too. |
| `set_layout`, `set_mode`, `set_cell_size`, `set_row_height` (and `get_…`) | Change the layout, mode, cell size, and list row height after creating it. |
| `set_lines(on)` / `has_lines()` | Change or read whether cells and list rows have lines around them. |
| `columns()` | The grid columns shown at the palette's current width. |
| `item_rect(index)` / `item_at(point)` / `slots()` | Where items and headers are, in the palette's coordinates. |
| `content_size(width)` | The size its rows take at a width. |
| `drag_image()` | The dotted drag image it shows (Drag mode, once it is in a window). |

### Filtering

Pair the palette with a [text field](../widgets/text-field.md) and narrow it as the user types:

```rust
use pushrod::event::Event;
use pushrod::engine::Ui;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tool_palette::ToolPalette;
use pushrod_widgets::text_field::TextField;

fn follow_filter<S>(ui: &mut Ui<S>, field: WidgetId, palette: WidgetId, event: &Event) {
    if let Event::TextChanged { id } = event
        && *id == field
    {
        let text = ui.get::<TextField>(field).map(TextField::text).unwrap_or_default();

        if let Some(palette) = ui.get_mut::<ToolPalette>(palette) {
            palette.set_filter(&text);
        }
    }
}
```

### Dragging items out

In Drag mode the palette registers itself as a drag source when it is added to a window. A press selects an item; moving the pointer a few pixels starts a drag carrying a `ToolDrag { palette, index, name }`, and a dotted outline with the item's name (`ToolDragImage`) follows the pointer. A drop target accepts it like any payload:

```rust
use pushrod::dnd::DropTarget;
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tool_palette::ToolDrag;

fn accept_tools(engine: &mut Engine<Vec<String>>, form: WidgetId) {
    engine.set_drop_target(form, DropTarget::new().accepts::<ToolDrag>());
    engine.on_drop(form, |placed, _ui, payload| {
        if let Some(tool) = payload.get::<ToolDrag>() {
            placed.push(tool.name.clone());
        }
    });
}
```

## Keyboard

The palette takes the keyboard focus; a dotted outline marks the current item (white on a selected one).

| Key | What it does |
|---|---|
| **Left** / **Right** | The previous or next item. |
| **Up** / **Down** | The nearest item in the row above or below. |
| **Space** / **Return** | Select mode: selects the item. Click mode: activates it. Drag mode: selects it and activates it, so a keyboard user can place it without dragging. |

## Events

| Event | When | Callback |
|---|---|---|
| `ToolSelectionChanged { id, index }` | An item is selected (Select and Drag modes) | `on_tool_selected(id, \|state, ui, id, index\| ..)` |
| `ToolActivated { id, index }` | An item is clicked (Click mode), or Space or Return is pressed on it (Click and Drag modes) | `on_tool_activated(id, \|state, ui, id, index\| ..)` |
| `ToolDragStarted { id, index }` | An item is dragged out (Drag mode) | `on_drag_start(id, \|state, ui, id, index\| ..)` |

The three are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `engine.on_custom::<ToolActivated, _>(..)` receives every palette's. The callbacks come from the `ToolPaletteCallbacks` trait, implemented for `Engine`. With each selection the palette also emits the standard `SelectionChanged { id }`, and with each activation the standard `Activated { id }`, so the core `engine.on_selection_change(palette, ..)` and `engine.on_activate(palette, ..)` work too (read `selected()` in them). The drop itself arrives at the drop target, as `Dropped`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and the drag emits the usual engine events (`DragStarted`, `DragEnded`).

## Notes

- **Tooltips:** in a grid, the palette sets its own tooltip to the name of the item under the pointer, replacing any tooltip you gave it. A list shows the names instead.
- **Size:** a palette given no size grows as items are added. Once it is sized (by `.size`, `set_size`, or a layout), it keeps that size, the grid reflows to the width, and rows past the bottom are cut off; put a long palette in a scroll view.
- **Drag image:** one `ToolDragImage` serves every palette in the window; the first palette in Drag mode adds it to the root, hidden. While a drag is in progress, the root's layout leaves it out, so a window with a root layout does not reflow.
- **Dragging from off an item:** a drag that starts on a header, a gap, or empty space carries nothing, shows an empty outline, and drops nowhere. Each item belongs to its own press only, so a palette disabled after a press does not drag that item out later.
- **Changing modes:** a palette that has been in a window in Drag mode stays a drag source if its mode changes; a drag from it then carries nothing and drops nowhere.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Tool Palette**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Delphi's component palette, AmigaOS palette.gadget and ReAction speedbar, NeXTSTEP NSMatrix, paint-program tool boxes (GEM paint programs, MacPaint), Win32 toolbars in check-group mode. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's widget palette uses it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
