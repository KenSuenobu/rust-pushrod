---
sidebar_position: 10.2
title: Hex view and hex editor
description: "Binary data in offset, hex, and text columns: a selection shown in both columns, find bytes or text, go to an offset, copy as hex or text, and overwrite or insert editing with undo and redo, read a page at a time so a file of a gigabyte scrolls smoothly."
---

# Hex view and hex editor

`HexView` (module `pushrod_extra_widgets::hex_view`, registered as `extra.hex_view`) shows binary data in three columns: the **offset** of each row, the row's bytes in **hex**, and the same bytes as **text**. It finds bytes or text, goes to an offset, copies as hex or as text, and, when editable, overwrites or inserts bytes with undo and redo. Use it for serial and raw sessions, file previews, and debugging.

It is drawn flat: white, a one-pixel frame, a header over the columns, gray offsets, black bytes, and a standard [scroll bar](../widgets) along the right edge. The cursor and the selection are drawn in both columns: inverted in the column that has the keyboard, gray in the other. Bytes changed since the data was set are red.

![Six steps: the offset, hex, and text columns with the cursor on a byte; a drag in the hex column selecting IHDR, which the text column shows too (SelectionChanged); find selecting Pushrod from the text column (SelectionChanged); go_to near the end of a 1 GB file (SelectionChanged); overwriting with 4, 1, 2, the changed bytes red and the cursor waiting for the low digit (ValueChanged); and insert mode pushing the rest along after CA FE (ValueChanged)](/img/screenshots/hex-view.png)

```text
  HexView (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    Source["ByteSource<br/>(Vec, FileSource, ...)"] -- "64 KiB pages,<br/>only where it looks" --> View["HexView"]
    Edits["Edits<br/>(piece table, undo, redo)"] --- View
    App["Application"] -- "find, go_to,<br/>set_editable" --> View
    View -- "SelectionChanged, ValueChanged,<br/>BytesCopied" --> App
```

## Creating it

```rust checked title="src/build_hex_view.rs"
use std::io;
use std::path::Path;

use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::hex_view::{FileSource, HexView, HexViewCallbacks, parse_hex};

/// What the user copied out of the hex view.
#[derive(Debug, Default)]
pub struct Copies {
    /// The copied texts, in order.
    pub texts: Vec<String>,
}

/// Adds an editable hex view showing a file, read only where the view looks.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
/// * `path` - The file.
///
/// # Returns
///
/// The view's ID.
///
/// # Errors
///
/// The error from opening the file.
pub fn build(engine: &mut Engine<Copies>, path: &Path) -> io::Result<WidgetId> {
    let mut view = HexView::new().at(10, 10).editable(true);

    view.set_source(FileSource::open(path)?);

    let hex = engine.add_widget(view);

    // Ctrl+C copied the selection: remember what it was.
    engine.on_bytes_copied(hex, |copies, _ui, _id, text| {
        copies.texts.push(text.to_string());
    });

    Ok(hex)
}

/// Finds what a user typed in a find field: hex such as `49 48 44 52` when it reads as hex,
/// and text otherwise.
///
/// # Arguments
///
/// * `engine` - The engine holding the view.
/// * `hex` - The view.
/// * `typed` - The text of the find field.
///
/// # Returns
///
/// Where the match starts, or `None` if there is none.
pub fn find(engine: &mut Engine<Copies>, hex: WidgetId, typed: &str) -> Option<u64> {
    let view = engine.widgets().get_as_mut::<HexView>(hex)?;
    let needle = parse_hex(typed).unwrap_or_else(|| typed.as_bytes().to_vec());

    view.find(&needle)
}

/// Saves the edited bytes, a megabyte at a time, so a large file is never held whole.
///
/// # Arguments
///
/// * `engine` - The engine holding the view.
/// * `hex` - The view.
/// * `out` - Where to write.
///
/// # Errors
///
/// The error from writing.
pub fn save(engine: &mut Engine<Copies>, hex: WidgetId, out: &mut impl io::Write) -> io::Result<()> {
    let Some(view) = engine.widgets().get_as::<HexView>(hex) else {
        return Ok(());
    };
    let mut buf = vec![0; 1 << 20];
    let mut offset = 0;

    while offset < view.len() {
        let read = view.read(offset, &mut buf);

        if read == 0 {
            break;
        }

        out.write_all(&buf[..read])?;
        offset += read as u64;
    }

    Ok(())
}
```

Save to a new file and rename it over the old one: the view reads the old file while it is shown.

| Builder | What it sets | Default |
|---|---|---|
| `HexView::new()` | An empty, read-only view. | (required) |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size in pixels. | `fitting_width()` wide and tall enough for 16 rows |
| `.data(bytes)` | The bytes, held in memory. | none |
| `.bytes_per_row(count)` | The bytes in a row, from 1 to 64. The view is not resized. | 16 |
| `.editable(editable)` | Whether the user may change the bytes. | `false` |
| `.edit_mode(mode)` | `EditMode::Overwrite` or `EditMode::Insert`. | `Overwrite` |

In a form file, `extra.hex_view` takes the common properties and `bytes_per_row` (int, 1 to 64, default 16), `editable` (bool, default `false`), and `mode` (text: `overwrite` or `insert`). It is made wide enough for its rows, and starts with no data: the application sets it.

## Where the bytes come from

A `ByteSource` gives the bytes before any edits. `Vec<u8>` is one (`set_data`), and `FileSource::open(path)` reads a file. For anything else (a device, a remote session, a process's memory), implement the trait's `len` and `read_at(offset, buf)`, and pass it to `set_source`.

The view **reads only the bytes it draws or searches**, 64 KiB at a time, and keeps the last 32 pages it read (2 MiB). Opening a gigabyte reads nothing; showing its end reads one page; scrolling through it reads a page each 4,096 rows of 16 bytes. Offsets are written with 8 hex digits, and more for data of 4 GiB and over.

## Methods

| Method | What it does |
|---|---|
| `set_data(bytes)` / `set_source(source)` | Shows new bytes. The cursor goes to the start; the selection, the edits, and the undo steps are dropped. |
| `len()` / `is_empty()` | The length of the data, with the edits. |
| `read(offset, buf)` | Copies bytes of the data, with the edits, and returns how many: to save, or to show elsewhere. |
| `set_bytes_per_row(count)` / `get_bytes_per_row()` | The bytes in a row, from 1 to 64. |
| `fitting_width()` | The width in pixels that shows every column and the scroll bar; ask again after changing the bytes per row. |
| `cursor()` / `go_to(offset)` | Where the cursor is, and moving it. `go_to` scrolls the offset into view, and returns `false` past the data. |
| `selection()` / `select(range)` / `select_all()` / `clear_selection()` | The selected offsets, as a range. `select` puts the cursor on the last selected byte. |
| `find(needle)` / `find_previous(needle)` | Selects the next or previous match of some bytes from the cursor, going round the end, and returns where it starts. |
| `selected_hex()` / `selected_text()` | The selection as the hex column shows it (`49 48 44 52`) and as the text column shows it (`IHDR`, with `.` for a byte that is not printable). |
| `set_editable(editable)` / `is_editable()` | Whether the user may change the bytes. A read-only view still selects, finds, and copies. |
| `set_edit_mode(mode)` / `get_edit_mode()` | Overwrite or insert. |
| `undo()` / `redo()` / `can_undo()` / `can_redo()` / `is_modified()` | The undo steps. `is_modified` is `true` while there is an edit to undo. |
| `active_column()` / `set_active_column(column)` | `HexColumn::Hex` or `HexColumn::Text`: where typing goes, and how Ctrl+C copies. |
| `first_visible_offset()` | The offset of the first byte of the top row. |
| `byte_rect(offset, column)` | Where a byte is drawn in a column, relative to the view, or `None` when it is out of view. |
| `scroll_bar()` | The ID of the `"scroll"` part. |

`parse_hex(text)` reads hex a user types: two digits a byte, in either case, separated by spaces, commas, or nothing, each optionally after `0x` (`DE AD BE EF`, `deadbeef`, `0x89, 0x50`). It returns `None` for anything else, so an application can fall back to finding the text.

Every [common widget method](../widgets) works too. A `foreground`, `background`, or `border` color set with `set_style` replaces the view's.

## Finding and going to an offset

`find` starts after the cursor, or after the start of the selection, so calling it again steps to the next match; past the end it goes round to the start. `find_previous` steps back the same way. A match is selected and scrolled into view. A search reads the data a megabyte at a time and stops at the first match: in a gigabyte, a search that finds nothing reads the whole file, which takes as long as reading it.

The view has no find field of its own: the application gives it one, as [the Extra Showcase](extra-showcase.md) does with a text field and Find Text, Find Hex, Previous, and Go To buttons.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click | Moves the cursor to the byte, and gives that column (hex or text) the keyboard. |
| Drag | Selects from the byte the button went down on. Dragging above or below the rows scrolls. |
| Shift-click | Extends the selection to the byte clicked. |
| Wheel or trackpad | Scrolls three rows a step. |
| Arrows, Page Up, Page Down | Move the cursor a byte, a row, or a page. With Shift, they select. |
| Home / End | The start or end of the row; with Ctrl, of the data. |
| Tab | From the hex column to the text column, then on to the next widget; Shift+Tab goes back. |
| Ctrl+A | Selects every byte. |
| Ctrl+C or Ctrl+Insert | Copies the selection as the column with the keyboard shows it, and posts `BytesCopied`. |
| Ctrl+Shift+C | Copies the selection as the other column shows it. |
| Hex digit, in the hex column | Edits the byte under the cursor: the first digit sets its high half, and the cursor waits on the low half; the second sets the low half and moves on. |
| Character, in the text column | Writes printable ASCII as a byte, and moves on. |
| Insert | Switches between overwrite and insert. |
| Backspace / Delete | Removes the byte before or under the cursor, or the selection. |
| Ctrl+Z | Undoes the last edit. The two digits of a byte are one step. |
| Ctrl+Y or Ctrl+Shift+Z | Redoes. |

Editing keys do nothing in a read-only view. On macOS, ⌘ works where Ctrl is written.

In **overwrite** mode typing replaces bytes and the data keeps its length; in **insert** mode it puts new bytes before the cursor and moves the rest along. Typing with a selection starts at the selection's first byte, and in insert mode replaces the selection. In an editable view the cursor can go past the last byte, where typing adds bytes in either mode.

Edits never write to the source: they are kept as a piece table over it, so an edit in a gigabyte costs what it costs in a kilobyte. Read the result with `read`.

A screen reader hears a group named "Hex view" whose value is the cursor's offset and byte, or the selection's length, offset, and bytes.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The user typed, deleted, undid, or redid | `on_value_change(id, \|state, ui\| ..)` |
| `SelectionChanged { id }` | The user moved the cursor or changed the selection | `on_selection_change(id, \|state, ui\| ..)` |
| `BytesCopied { id, text }` | The selection was copied to the clipboard, as hex or as text | `on_bytes_copied(id, \|state, ui, id, text\| ..)` |

`BytesCopied` is a [custom event](../events/custom-events.md) whose payload is the struct of the same name; its callback comes from the `HexViewCallbacks` trait, implemented for `Engine`. `ValueChanged` and `SelectionChanged` are the standard events. Changes made from code (`set_data`, `find`, `go_to`, `undo`) emit nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Hex View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: HxD, Hex Fiend, KDE Okteta, GNU Emacs hexl-mode, the xxd and hexdump dumps, debugger memory windows such as Visual Studio's. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
