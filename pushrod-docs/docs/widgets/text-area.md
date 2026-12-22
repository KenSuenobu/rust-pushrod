---
sidebar_position: 15.5
title: Text Area
description: Multi-line plain text for notes, descriptions, and logs, with wrapping, selection, the clipboard, undo, and a read-only mode.
---

# Text Area

`TextArea` (module `pushrod_widgets::text_area`): multi-line plain text, for notes, descriptions, and logs. It wraps long lines, keeps a caret and a selection across lines, uses the clipboard, records each edit on the engine's undo stack, and has a read-only mode and an `append` method for log output. A scroll bar at the right edge shows where the view is in the text.

Only the rows in view are drawn, and a line is measured for wrapping only when it changes, so a text of ten thousand lines scrolls as smoothly as a short one. For a single line, use a [Text Field](text-field.md).

![The Text Area page of the showcase: a notes area holding a three-line letter with "quick update" selected, and below it a read-only log scrolled to its last entries, "Job 10000 finished" at the bottom](/img/screenshots/showcase-page-text-area.png)

```mermaid
flowchart LR
    Key[Typing, Return, Backspace, paste] --> Edit[Text changes]
    Edit --> Changed[TextChanged]
    Edit --> Undo[Engine undo stack]
    Edit --> Wrap[Changed line wrapped again]
    Wrap --> Paint[Rows in view drawn]
    Append[append from code] --> Wrap
    Focus[Focus leaves] --> Finished[EditingFinished]
```

## Creating it

```rust checked title="src/notes.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::text_area::TextArea;

/// The notes area of a fictional order form, and a read-only log beside it.  Returns both IDs.
pub fn build_notes(engine: &mut Engine) -> (WidgetId, WidgetId) {
    let notes = engine.add_widget(
        TextArea::new()
            .at(20, 20)
            .size(320, 120)
            .placeholder("Notes")
            .with_text("Dear Customer,\nThanks for the quick update\non the release."),
    );
    let log = engine.add_widget(TextArea::new().at(360, 20).size(320, 120).read_only(true));

    engine.on_text_change(notes, move |_state, ui| {
        let lines = ui
            .widgets()
            .get_as::<TextArea>(notes)
            .map_or(0, TextArea::line_count);

        if let Some(log) = ui.widgets().get_as_mut::<TextArea>(log) {
            log.append(&format!("\nNotes now have {lines} lines"));
        }
    });

    (notes, log)
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `TextArea::new()` | | | An empty, editable area. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `320, 120` | Width and height in pixels, the scroll bar included. |
| `with_text(text)` | `&str` | empty | The starting text; `\n` separates lines. |
| `placeholder(text)` | `impl Into<String>` | empty | Gray text shown while the area is empty. |
| `read_only(on)` | `bool` | `false` | Refuses every edit, and draws no caret; selecting, copying, and scrolling still work. |
| `key_bindings(bindings)` | `KeyBindings` | the application's | Key bindings of the area's own, such as `KeyBindings::mac()`. |

## Methods

| Method | Does |
|---|---|
| `text()` | The whole text, lines joined with `\n`. |
| `set_text(text)` | Replaces the text, emitting nothing. The caret goes to the end. |
| `append(text)` | Adds text at the end, emitting nothing. Start it with `\n` to begin a new line. If the end of the text was in view, it stays in view; if the reader scrolled up, the view stays put. |
| `line_count()` / `line(index)` | How many lines the text has (at least one), and one line without its line break. |
| `selected_text()` | The selection, with `\n` between lines. |
| `caret()` | The caret's `TextPosition { line, column }`; columns count `char`s. |
| `select(anchor, caret)` | Selects from `anchor` to `caret` (equal for no selection) and scrolls to the caret. |
| `insert_text(text, ctx)` | Inserts text at the caret as one edit (one `TextChanged`, one undo step), as a paste does. |
| `is_read_only()` / `set_read_only(on)` | Whether edits are refused. |
| `first_visible_row()` / `row_count()` | The first row in view, and how many rows the text has after wrapping. |

Text given to `with_text`, `set_text`, `append`, or a paste is cleaned up the same way: `\r\n` and `\r` become `\n`, a tab becomes four spaces, and other control characters are dropped.

The area has three [properties](../forms/property-introspection.md): `text`, `read_only`, and `placeholder`.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `TextChanged { id }` | Every edit by the user: typing, Return, deleting, cutting, and once for a whole paste. Not for `set_text` or `append`. | `on_text_change(id, ..)` |
| `EditingFinished { id }` | The area loses the focus. Return starts a new line instead. | `on_editing_finished(id, ..)` |
| `ViewportChanged { id, offset }` | The user scrolls (wheel, scroll bar, Page Up and Page Down); `offset.y` is the first row in view. | `on_event` |

Like every widget it can also receive application-defined custom events in `handle_event`.

## Keys and mouse

The editing keys come from the [key bindings](text-field.md#key-bindings), as in a text field: Left and Right, word movement, Select All, Copy, Cut, Paste, Undo, and Redo. At the ends of a line, Left, Right, Backspace, and Delete cross the line break. The text area adds:

| Key | What it does |
|---|---|
| Return | Starts a new line (nothing in a read-only area). |
| Up, Down | Moves one row, keeping the caret's horizontal place across short rows. Up on the first row goes to the start, Down on the last row to the end. |
| Page Up, Page Down | Scrolls a page and moves the caret with it. |
| Home, End | The start and end of the line. |
| Ctrl+Home, Ctrl+End (Cmd+Up, Cmd+Down on macOS) | The start and end of the text. |
| Shift with any of them | Extends the selection. |
| Tab | Moves the focus to the next widget, as in a form. |

A click places the caret, a drag selects (and scrolls when it leaves the area), Shift+click extends the selection, a double click selects a word, and a triple click a line. The wheel scrolls three rows a step; at the top or bottom it passes the wheel on to a scrolling parent. On the scroll bar, an arrow scrolls a row, the track a page, and the thumb drags. On X11 and Wayland a finished selection is offered as the primary selection, and a middle click pastes it.

## Undo

Undo and Redo go to the engine's one [undo stack](../concepts/undo-and-redo-command-stack.md), which records each edit through the `text` property, as it does for a text field. Typing merges into one step until the focus moves or a paste ends it; a paste is a step of its own.

## Input methods (IME)

While an input method composes, its text is drawn underlined at the caret and is not part of `text()`: it sends no `TextChanged` until it is committed. The caret is reported to the platform, so the candidate window opens beside it. See [Text Input and IME](../guides/text-input-and-ime.md).

## Logs

A read-only area written with `append` is a log. Each `append` adds to the end without emitting anything, wraps only the new lines, and keeps the newest entry in view while the reader is at the bottom:

```rust checked title="src/job_log.rs"
use pushrod::cache::WidgetCache;
use pushrod::widget::WidgetId;
use pushrod_widgets::text_area::TextArea;

/// Adds one entry to the log of a fictional print queue.
pub fn log_job(cache: &mut WidgetCache, log: WidgetId, job: u32) {
    if let Some(area) = cache.get_as_mut::<TextArea>(log) {
        let line = format!("Job {job} finished");

        if area.text().is_empty() {
            area.append(&line);
        } else {
            area.append(&format!("\n{line}"));
        }
    }
}
```

## Notes

- Drawn as in the design mockup: a white box with a one-pixel border, the text 6 pixels in, the selection inverted, and the caret a one-pixel line. The scroll bar is 16 pixels wide, with an arrow box at each end and a gray thumb whose length shows how much of the text is in view. The focus shows as the engine's focus outline.
- Lines wrap after a space where they can; spaces that do not fit hang at the end of the row, and a word longer than a row breaks where it must. The text area has no horizontal scrolling.
- The scroll bar is always shown, so the room for text, and the wrapping, do not change as lines are added.
- The text area scrolls itself rather than relying on a [Container](container.md): a container holds its content's whole height in textures, which ten thousand lines would not fit. It can still be placed in a container like any widget.
- The area is not in the [widget registry](registry.md) yet: create it in code.

## Design credits

Inspired by: Plain-text editors in Qt, GTK, the classic Mac, and Windows. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Saving and loading the area in forms (the widget registry).
- Right-to-left text areas: the scroll bar stays at the right edge for now.
