---
sidebar_position: 9.56
title: Icon grid
description: "Icons with captions in a grid that scrolls: rubber-band selection, keyboard navigation, type to find, drag and drop, and renaming in place."
---

# Icon grid

`IconGrid` (module `pushrod_extra_widgets::icon_grid`, registered as `extra.icon_grid`) shows many items as **icons with captions, in a grid that scrolls**: file managers, image browsers, and launchers.

![Three steps: eight document icons in a grid of four columns, Report, Notes, Budget, and Photo above Draft, Plan, Ideas, and Todo; a dotted rubber band dragged over Notes, Budget, Plan, and Ideas, which are selected (SelectionChanged); and Ideas being renamed to Ideas 2 in a text field over its caption (Renamed)](/img/screenshots/icon-grid.png)

- **Each cell is an [icon widget](../widgets/icon-widget.md)**: a picture with its caption under it, the caption inverted while it is selected.
- **The cells stand in a [container](../widgets/container.md)** that scrolls up and down once they no longer fit.
- **Reflowing:** as many columns as fit, and the cells share the width evenly. Resizing the grid lays them out again.
- **Only the cells in view are made**, and they are used again as the grid scrolls, so a folder of thousands of files costs no more than one screen.
- **Selecting:** click, Ctrl-click, Shift-click, or drag a dotted rubber band from empty space.
- **Keyboard:** the arrow keys move the selection, and typing jumps to the first caption that starts with what was typed.
- **Drag and drop:** drag icons between two others to move them there, or out to another widget.
- **Renaming in place:** F2 puts a text field over the caption.

The icons come from an `IconSource`: how many there are, and each one's picture and caption. A `Vec<IconItem>` is a ready-made source that can be renamed and reordered.

```mermaid
flowchart LR
    U[click, band, key, or drag] --> G[IconGrid]
    G -- pictures and captions in view --> S[IconSource]
    G -- rename / move_items --> S
    G -- fills --> I[icon widgets in the container]
    G -- SelectionChanged / IconActivated / Renamed --> A[application callbacks]
```

## Creating it

```rust checked title="src/documents.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::icon_grid::{IconGrid, IconGridCallbacks, IconItem};

/// What the user did in the grid.
#[derive(Debug, Default)]
pub struct Session {
    /// The documents opened so far, newest last.
    pub opened: Vec<usize>,
    /// The documents renamed so far, with their new names.
    pub renamed: Vec<(usize, String)>,
}

/// Adds a grid of documents, with Notes selected.
///
/// # Arguments
///
/// * `engine` - The engine to add the grid to.
///
/// # Returns
///
/// The grid's ID.
pub fn build(engine: &mut Engine<Session>) -> WidgetId {
    let documents: Vec<IconItem> = ["Report", "Notes", "Budget", "Photo"]
        .into_iter()
        .map(|caption| IconItem::new("assets/document.png", caption))
        .collect();
    let mut grid = IconGrid::new(documents)
        .cell_size(size(80, 64))
        .at(10, 10)
        .size(330, 140);

    grid.set_selection(&[1]);

    let grid = engine.add_widget(grid);

    engine.on_icon_activate(grid, |session, _ui, _id, index| {
        session.opened.push(index);
    });
    engine.on_rename(grid, |session, _ui, renamed| {
        session.renamed.push((renamed.index, renamed.text.clone()));
    });
    grid
}
```

| Builder | What it sets | Default |
|---|---|---|
| `IconGrid::new(source)` | The icons, from any `IconSource`, such as a `Vec<IconItem>`. Nothing is selected. | |
| `.cell_size(size)` | The size of each cell: the picture, the caption, and the space around them. Each side is at least `MIN_CELL_SIDE` (16). | `DEFAULT_CELL_SIZE` (80 by 64) |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, the frame and the scroll bar included. | 322, 130: four cells across, two down |

`IconItem::new(image, caption)` makes one icon. The image is the path of a picture file, or the name `pushrod::image_data::register` gave a picture in memory; one that cannot be loaded is drawn as a crossed box.

In a form file, `extra.icon_grid` takes the common properties, `items` (text, one icon per line: the caption, optionally followed by a tab and the picture's path), `cell_width` (int, default 80), and `cell_height` (int, default 64).

## The source

`IconSource` is the trait the grid reads. It asks for the picture and caption of an icon only while the icon is in view.

| Method | What it does |
|---|---|
| `len()` | How many icons there are. |
| `image(index)` | The picture of an icon. |
| `caption(index)` | The caption of an icon. Also read while the user types to find one. |
| `rename(index, caption)` | Gives an icon a new caption, when the user renames it. Returns `false` to keep the old one. The default refuses. |
| `move_items(indices, to)` | Moves icons, in order, to the gap `to` (0 before the first icon, `len()` after the last), when the user drops them there. Returns `false` to leave them. The default refuses. |

`Vec<IconItem>` implements all of them.

## The selection

| Method | What it does |
|---|---|
| `selection()` | The selected icons, in increasing order. |
| `set_selection(&[..])` | Selects icons, replacing the selection, and scrolls the first into view. Emits nothing. |
| `cursor()` | The icon the keyboard is on: the arrow keys move from it, and Return and F2 act on it. |
| `start_rename(index)` | Starts renaming an icon in place, as F2 does. Returns `false` past the end. |
| `renaming()` | The icon being renamed, or `None`. |
| `len()`, `caption(index)` | How many icons there are, and an icon's caption. |
| `column_count()` | How many cells fit across at the grid's present size. |
| `get_cell_size()` / `set_cell_size(size)` | The size of each cell. |
| `update_source::<T>(\|source\| ..)` | Changes the source, then reads it again. Selected icons past the new end are no longer selected. Returns `false` if the source is not a `T`. |
| `refresh()` | Reads the icons again, after the source changed by itself. |

The parts are `container` (the [container](../widgets/container.md) the cells scroll in), `editor` (the [text field](../widgets/text-field.md) shown while a caption is renamed), and `mark` (the line that shows where dragged icons go). The cells are children of the container's content.

## Mouse and keyboard

The keyboard focus is on the grid itself; a dotted outline marks the cell the keyboard is on.

| Input | What it does |
|---|---|
| **Click** an icon | Selects it alone. |
| **Ctrl-click** (**Command-click** on macOS) | Adds the icon to the selection, or takes it out. |
| **Shift-click** | Selects every icon from the one clicked last to this one. |
| **Drag** from empty space | A dotted rubber band selects the icons it touches. With **Ctrl** or **Shift**, it adds them to the selection. |
| **Click** empty space | Clears the selection. |
| **Arrow keys**, **Page Up** / **Page Down**, **Home** / **End** | Move the selection; **Shift** extends it. The grid scrolls to keep it in view. |
| **Ctrl+A** | Selects every icon. |
| Typing | Jumps to the first icon whose caption starts with what was typed in quick succession. |
| **Double-click**, or **Return** | Activates the icon. |
| **F2** | Renames the icon in place. **Return**, or a click elsewhere, keeps the new caption; **Escape** drops it. |
| **Drag** an icon | Drags the selected icons. Dropped between two icons of the grid, they move there, where a line shows; dropped on another widget that accepts an `IconDrag`, that widget gets them. **Escape** cancels. |

## Events

| Event | When | Callback |
|---|---|---|
| `SelectionChanged { id }` | The user changes the selection | `engine.on_selection_change(id, \|state, ui\| ..)` |
| `IconActivated { id, index }` | Double-click or Return | `on_icon_activate(id, \|state, ui, id, index\| ..)` |
| `Renamed { id, index, text }` | The user renames an icon, and the source takes the caption | `on_rename(id, \|state, ui, renamed\| ..)` |

`IconActivated` and `Renamed` are [custom events](../events/custom-events.md) whose payload is the struct of the same name; their callbacks come from the `IconGridCallbacks` trait, implemented for `Engine`. The grid also emits the standard `Activated { id }` with every `IconActivated`, so `engine.on_activate` works with its ID.

Icons dropped on another widget reach the application as the standard `Dropped { id, payload }` (see [drag and drop](../events/drag-and-drop-within-the-application.md)); the payload is an `IconDrag { id, indices }`: the grid they came from, and the icons, as its source numbers them. A drop target accepts it with `DropTarget::new().accepts::<IconDrag>()`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Events from code:** `set_selection`, `start_rename`, `update_source`, and `refresh` emit nothing.
- **Reordering:** moving icons dropped on the grid is up to the source's `move_items`; afterwards the moved icons are selected in their new place.
- **Scrolling while renaming:** scrolling the icon being renamed out of view keeps the new caption, as a click elsewhere does.
- **Right to left:** the cells keep running from left to right.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Icon Grid**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSCollectionView, GTK GtkIconView and GtkGridView, Qt QListView in icon mode, KDE file views, Motif XmContainer (spatial mode), Win32 list view in icon mode, the Atari and Amiga desktops. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
