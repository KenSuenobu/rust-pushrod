# Hex view and hex editor: widget roadmap

> **Issue:** [#776](https://github.com/KenSuenobu/rust-pushrod/issues/776) (extra-widgets 7.2) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/hex-view.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Offset, hex, and text columns with selection, find, go to offset, and editing with undo, paged for files of any size.

Binary data (serial and raw sessions, file previews, debugging) is read in hex.

*Ideas from:* HxD, Hex Fiend, KDE Okteta, GNU Emacs hexl-mode, the xxd and hexdump dumps, debugger memory windows such as Visual Studio's. Names and behavior are Pushrod's own.

## What it does

`HexView` shows bytes in three columns: the offset of each row, the row's bytes in hex, and the same bytes as text, where a byte that is not printable ASCII is a gray `.`. A header names the column offsets. The bytes per row are adjustable (`set_bytes_per_row`, 1 to 64, 16 by default). The cursor and the selection are drawn in both columns: inverted in the column with the keyboard, gray in the other.

The bytes come from a `ByteSource`: a `Vec<u8>`, a `FileSource`, or anything that reads bytes at an offset. The view reads only what it draws or searches, 64 KiB at a time, and keeps the last 32 pages (2 MiB), so a file of a gigabyte or more opens at once and scrolls smoothly.

`find` and `find_previous` select the next or previous match of some bytes, going round the end; `parse_hex` reads hex a user types (`49 48 44 52`, `deadbeef`, `0x89, 0x50`). `go_to` moves the cursor to an offset. Both scroll into view. Ctrl+C copies the selection as the column with the keyboard shows it, Ctrl+Shift+C as the other column shows it.

When editable, typing hex digits in the hex column or characters in the text column overwrites, or in insert mode (the Insert key) inserts; Backspace and Delete remove bytes. Changed bytes are red. Ctrl+Z undoes, Ctrl+Y or Ctrl+Shift+Z redoes, and the two digits of a byte are one undo step. The edits are kept as a piece table over the source, which is never copied or written; `read` gives the edited bytes, to save them.

The work is in four parts: the widget (`hex_view.rs`), the sources and the page cache (`hex_view/source.rs`), the edits with undo and redo (`hex_view/buffer.rs`), and finding (`hex_view/find.rs`).

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.2: Hex view and hex editor](../mockups/xw-7.2-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The user typed, deleted, undid, or redid | `on_value_change(id, ..)` |
| `SelectionChanged { id }` | The user moved the cursor or changed the selection | `on_selection_change(id, ..)` |
| `BytesCopied { id, text }` | The selection was copied, as hex or as text | `on_bytes_copied(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- composite parts the application can retrieve and modify ([Pushrod 5.2](https://github.com/KenSuenobu/rust-pushrod/issues/57))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] A 1 GB file scrolls smoothly (paged)
- [x] Find and go to offset work
- [x] Edits undo and redo

## Depends on

None.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/hex_view.rs (new)`, `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
