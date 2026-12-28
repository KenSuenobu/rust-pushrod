---
sidebar_position: 10.1
title: Terminal view
description: "The cell grid of a terminal: colored cells with bold, italic, underline, inverse, and dim, a block, bar, or underline cursor, mouse selection by character, word, and line, scrollback, wide characters, and combining marks, fed by any emulator."
---

# Terminal view

`TerminalView` (module `pushrod_extra_widgets::terminal_view`, registered as `extra.terminal_view`) draws the screen of a terminal: a grid of cells, a cursor, a selection, and the lines that scrolled off the top. It **draws cells and reads no escape sequences**. A terminal emulator, or any code with colored text to show (a build runner, a remote shell), keeps the terminal's state and tells the view which cells changed.

For plain lines that only pile up, a [log view](log-view.md) is simpler. Use the terminal view when the output has colors and attributes, a cursor, or is rewritten in place.

It is drawn flat: white, a one-pixel frame, black text, and a standard [scroll bar](../widgets) along the right edge. Selected cells are inverted.

![Six steps: cells with colors, bold, dim, inverse, and underline, and a block cursor; the block, bar, underline, and unfocused cursors; a drag selecting by character across two rows (SelectionChanged); a double-click selecting the word contact-dialog, copied with Ctrl+Shift+C (TextCopied); a triple-click selecting a line; and the view scrolled back over wide characters that take two cells each and letters with combining marks](/img/screenshots/terminal-view.png)

```text
  TerminalView (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    Emulator["Emulator, or any<br/>source of colored text"] -- "put_text, set_cell,<br/>scroll_up, set_cursor" --> View["TerminalView"]
    View -- "changed lines only" --> Plans["Drawing calls<br/>kept for each line"]
    Plans --> Painter["Painter<br/>(glyph atlas)"]
    View -- "TextCopied,<br/>SelectionChanged" --> App["Application"]
    App -- "keys, from on_key_press" --> Emulator
```

## Creating it

The view is sized in cells: `TerminalView::new(80, 24)` is 80 columns by 24 rows, and takes the pixels that needs.

```rust checked title="src/build_terminal.rs"
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::terminal_view::{
    CellAttributes, CellStyle, TerminalView, TerminalViewCallbacks,
};

/// What the user copied out of the terminal.
#[derive(Debug, Default)]
pub struct Copies {
    /// The copied texts, in order.
    pub texts: Vec<String>,
}

/// Adds a terminal of 80 columns by 24 rows that keeps 5,000 lines of scrollback.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
///
/// # Returns
///
/// The view's ID.
pub fn build(engine: &mut Engine<Copies>) -> WidgetId {
    let terminal = engine.add_widget(TerminalView::new(80, 24).at(10, 10).scrollback(5_000));

    // Ctrl+Shift+C copied the selection: remember what it was.
    engine.on_copy(terminal, |copies, _ui, _id, text| {
        copies.texts.push(text.to_string());
    });

    terminal
}

/// Writes a line of build output on the cursor's row and moves the cursor to the next row, as a
/// line feed does.  A line that starts with `warning` or `error` gets that word in bold.
///
/// # Arguments
///
/// * `engine` - The engine holding the view.
/// * `terminal` - The view.
/// * `line` - The output line.
pub fn write_line(engine: &mut Engine<Copies>, terminal: WidgetId, line: &str) {
    let Some(view) = engine.widgets().get_as_mut::<TerminalView>(terminal) else {
        return;
    };
    let (row, _) = view.get_cursor();
    let bold = CellStyle::new().attributes(CellAttributes::BOLD);
    let (word, style) = if line.starts_with("warning") {
        ("warning", bold.foreground(Color::RGB(150, 100, 0)))
    } else if line.starts_with("error") {
        ("error", bold.foreground(Color::RGB(176, 0, 0)))
    } else {
        ("", CellStyle::new())
    };

    // `put_text` returns the column after the text, where the rest of the line goes on.
    let next = view.put_text(row, 0, word, style);

    view.put_text(row, next, &line[word.len()..], CellStyle::new());

    if row + 1 < view.rows() {
        view.set_cursor(row + 1, 0);
    } else {
        // On the last row the screen scrolls: its top row moves into the scrollback.
        view.scroll_up(1);
        view.set_cursor(row, 0);
    }
}
```

| Builder | What it sets | Default |
|---|---|---|
| `TerminalView::new(columns, rows)` | The size of the screen, in cells (at least 1 by 1). | (required) |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size in pixels. A view smaller than its screen shows the screen's bottom rows. | what the cells, the frame, and the scroll bar need |
| `.scrollback(lines)` | How many lines are kept above the screen; 0 keeps none. | 1000 |
| `.font(font)` | The font of the cells. Use a monospaced one. | the default font at 13 points |
| `.cell_size(w, h)` | The size of a cell in pixels, when the font's own does not suit. | from the font: three fifths of its size wide, and its size and a third high |
| `.cursor_style(style)` | `CursorStyle::Block`, `Bar`, or `Underline`. | `Block` |
| `.blinking(blink)` | Whether the cursor blinks. | `false` |

In a form file, `extra.terminal_view` takes the common properties and `columns` (int, default 80), `rows` (int, default 24), `scrollback` (int, default 1000), `cursor` (text: `block`, `bar`, or `underline`), and `blinking` (bool). Its screen starts empty: the application writes its cells.

## Cells

A `Cell` has a character, the combining marks drawn on it, and a `CellStyle`.

| Type | What it holds |
|---|---|
| `CellStyle` | `.foreground(color)` and `.background(color)`; left out, the view's own colors (black on white) are used. `.attributes(..)` takes `CellAttributes`. |
| `CellAttributes` | `BOLD`, `ITALIC`, `UNDERLINE`, `INVERSE` (foreground and background swapped), and `DIM` (the foreground mixed halfway into the background). Join them with `\|`: `CellAttributes::BOLD \| CellAttributes::INVERSE`. |
| `Cell` | `Cell::new(character)`, then `.style(style)`, `.with_mark(mark)` for a combining mark, and `.wide(wide)` when the emulator's width tables differ from the view's. `Cell::blank()` is an empty cell. |
| `ansi_color(index)` | A color of the 256-color palette terminals share, for an emulator that gives colors by number. |

**Wide characters** (CJK ideographs, kana, hangul, full-width forms) take two columns: writing one at column 4 fills columns 4 and 5, and the next character goes at column 6. A wide character that would start in the last column is left out, as terminals do. **Combining marks** (accents, dakuten, variation selectors) take no column: `put_text` joins a mark to the character before it, so `"cafe\u{301}"` fills four cells and the last one draws as `é`.

Each character is drawn centered in its cell, so the columns line up with any font; with a monospaced font whose letters are exactly one cell wide, the view draws runs of cells as one piece of text.

## Methods

| Method | What it does |
|---|---|
| `put_text(row, column, text, style)` | Writes text on a row from a column on, and returns the column after it. Text past the last column is left out; nothing wraps. |
| `set_cell(row, column, cell)` | Writes one cell. Returns `false` if the cell is not on the screen. |
| `set_row(row, cells)` | Replaces a row with the cells given; the rest of the row is empty. |
| `clear_row(row)` / `clear()` / `clear_scrollback()` | Empties a row, the screen, or the lines above the screen. |
| `scroll_up(count)` | Scrolls the screen up, as a line feed on the last row does: the top rows become scrollback and empty rows come in at the bottom. |
| `set_row_wrapped(row, wrapped)` | Says that a row goes on in the next one, because the emulator wrapped a long line. Copying joins such rows without a line break, and a triple-click selects them together. |
| `get_cell(row, column)` / `row_text(row)` | A cell of the screen, and a row's text without the spaces after it. |
| `columns()` / `rows()` / `resize_grid(columns, rows)` | The size of the screen in cells, and changing it. Nothing is reflowed: the emulator writes the rows again. |
| `grid_size()` | The size in pixels at which the view shows exactly its screen: the cells, the frame, and the scroll bar. |
| `set_cursor(row, column)` / `get_cursor()` | Where the cursor is. |
| `set_cursor_style(style)` / `set_cursor_blinking(blink)` / `set_cursor_visible(visible)` | The cursor's shape, whether it blinks, and whether it is drawn at all (programs hide it while they redraw). Each has a getter: `get_cursor_style()`, `is_cursor_blinking()`, `is_cursor_visible()`. |
| `set_scrollback(lines)` / `get_scrollback()` / `scrollback_len()` | The most lines kept above the screen, and how many there are now. |
| `scroll_offset()` / `set_scroll_offset(lines)` | How many lines back from the screen the view shows; 0 shows the screen. |
| `selected_text()` / `select_all()` / `clear_selection()` | The selection: what copying puts on the clipboard. |
| `cell_rect(row, column)` | Where a cell is drawn, relative to the view: for an input method's window at the cursor, or a menu at a word. |
| `set_font(font)` / `set_cell_size(w, h)` | The same as the builders, for a view already added. |
| `scroll_bar()` | The ID of the `"scroll"` part. |

Rows and columns count from 0, at the top left of the screen. Every [common widget method](../widgets) works too. A `foreground`, `background`, or `border` color set with `set_style` replaces the view's.

## The cursor

With the keyboard focus the cursor is a **block** (the cell inverted), a **bar** two pixels wide at the left of the cell, or an **underline** two pixels high. Without the focus it is a hollow box, whatever its style. A blinking cursor is shown for half a second and hidden for half a second while the view has the focus; it stays shown where the user asked for reduced motion, and starts shown again each time it moves. The cursor is not drawn while the view is scrolled back far enough to hide its row.

## Scrollback

`scroll_up` moves the top rows of the screen into the scrollback, up to the limit; older lines are dropped. The wheel, the scroll bar, and **Shift+PageUp** and **Shift+PageDown** show it. A view that is scrolled back **stays on the lines it shows** while output arrives, so reading old output is not interrupted; **Shift+End** or scrolling to the bottom shows the screen again.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Drag | Selects by character, from the cell the button went down on, across rows. Dragging above or below the cells scrolls. |
| Double-click | Selects the word. Dragging on adds whole words. |
| Triple-click | Selects the line, with the rows it wrapped onto. Dragging on adds whole lines. |
| Shift-click | Extends the selection to the cell clicked. |
| Click | Selects nothing. |
| Wheel or trackpad | Scrolls three lines a step. |
| Ctrl+Shift+C, Ctrl+Insert, or ⌘C | Copies the selected text to the clipboard and posts `TextCopied`. |
| Ctrl+C | Copies, but only while something is selected. With nothing selected the key is the application's, to send to the emulator as an interrupt. |
| Shift+PageUp / Shift+PageDown | Scrolls a page back or forward. |
| Shift+Home / Shift+End | Shows the oldest lines, or the screen. |

A word ends at a space or at one of `` , | ` " ' ( ) [ ] { } < > ; ``, so a path or a URL is one word. The selection ends at the end of a row's text, not at the right edge, and copied rows are joined with a line break. Ending a selection also offers its text as the primary selection, where the platform has one (middle-click paste on Linux). Writing on a selected row drops the selection, since the text it named is gone.

**Every other key is left for the application.** The view sends nothing to the emulator itself: register `Engine::on_key_press` for the view and pass the keys on.

A screen reader hears a group named "Terminal" whose value is the selected text, or the text of the screen when nothing is selected.

## Feeding it from an emulator

The view never asks for cells: the emulator's adapter writes the rows that changed, then places the cursor. Write only what changed: the view keeps the drawing calls of each line and works them out again only for a line that was written to, so a frame's cost follows the rows that changed, and a frame in which nothing changed draws nothing. A full screen of 200 columns by 60 rows rewritten on every frame stays well inside a 60 frames-a-second budget.

An adapter for [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) is a function of this shape, called when the emulator reports new output. It is a sketch, not part of `pushrod-extra-widgets`, which depends on no emulator; check the names against the version of the crate you use.

```rust
use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermDamage};
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor};
use pushrod::color::Color;
use pushrod_extra_widgets::terminal_view::{
    ansi_color, Cell, CellAttributes, CellStyle, TerminalView,
};

/// Copies the rows alacritty says changed into the view, then the cursor.
fn sync<L: EventListener>(term: &mut Term<L>, view: &mut TerminalView) {
    let rows: Vec<usize> = match term.damage() {
        TermDamage::Full => (0..view.rows()).collect(),
        TermDamage::Partial(lines) => lines.map(|damage| damage.line).collect(),
    };

    term.reset_damage();

    let content = term.renderable_content();
    let cursor = content.cursor.point;

    for row in rows {
        view.clear_row(row);
    }

    for indexed in content.display_iter {
        let row = indexed.point.line.0 as usize;
        let flags = indexed.cell.flags;

        // The second half of a wide character: the view fills it itself.
        if flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }

        let mut attributes = CellAttributes::NONE;

        for (flag, attribute) in [
            (Flags::BOLD, CellAttributes::BOLD),
            (Flags::ITALIC, CellAttributes::ITALIC),
            (Flags::UNDERLINE, CellAttributes::UNDERLINE),
            (Flags::INVERSE, CellAttributes::INVERSE),
            (Flags::DIM, CellAttributes::DIM),
        ] {
            if flags.contains(flag) {
                attributes = attributes | attribute;
            }
        }

        let mut style = CellStyle::new().attributes(attributes);

        if let Some(color) = color(indexed.cell.fg) {
            style = style.foreground(color);
        }

        if let Some(color) = color(indexed.cell.bg) {
            style = style.background(color);
        }

        let mut cell = Cell::new(indexed.cell.c)
            .wide(flags.contains(Flags::WIDE_CHAR))
            .style(style);

        for mark in indexed.cell.zerowidth().into_iter().flatten() {
            cell = cell.with_mark(*mark);
        }

        view.set_cell(row, indexed.point.column.0, cell);
    }

    view.set_cursor(cursor.line.0 as usize, cursor.column.0);
}

/// Turns an alacritty color into a Pushrod one; `None` keeps the view's own color.
fn color(color: AnsiColor) -> Option<Color> {
    match color {
        AnsiColor::Spec(rgb) => Some(Color::RGB(rgb.r, rgb.g, rgb.b)),
        AnsiColor::Indexed(index) => Some(ansi_color(index)),
        AnsiColor::Named(NamedColor::Foreground | NamedColor::Background) => None,
        AnsiColor::Named(name) => Some(ansi_color(name as u8)),
    }
}
```

This sketch rewrites every cell in view and clears only the damaged rows first; an adapter that skips the cells of rows outside `rows` writes less. It also leaves the scrollback to the emulator. To keep the scrollback in the view instead, call `scroll_up(count)` when the emulator scrolls its screen, before writing the rows.

When the terminal changes size, tell the emulator the new columns and rows, call `resize_grid` with the same numbers, and give the view the pixels `grid_size()` then returns.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TextCopied { id, text }` | The selected text was copied to the clipboard | `on_copy(id, \|state, ui, id, text\| ..)` |
| `SelectionChanged { id }` | The mouse selected other text, or none; reported when the button is released | `on_selection_change(id, \|state, ui\| ..)` |

`TextCopied` is a [custom event](../events/custom-events.md) whose payload is the struct of the same name; its callback comes from the `TerminalViewCallbacks` trait, implemented for `Engine`. `SelectionChanged` is the standard event, with `Engine::on_selection_change`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Terminal View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: xterm, the DEC VT100 and VT220 terminals, Alacritty, GNOME Terminal (VTE), Windows Terminal, macOS Terminal. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- The suite's Terminal app and Remote Terminal use it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
