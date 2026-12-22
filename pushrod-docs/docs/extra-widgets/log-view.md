---
sidebar_position: 9
title: Log view
description: "An append-only, scrolling view of lines for build output and logs: it follows the newest line, marks warnings and errors without relying on color, keeps the latest lines, and reports a double-clicked line."
---

# Log view

`LogView` (module `pushrod_extra_widgets::log_view`, registered as `extra.log_view`) is a read-only view of lines that arrive one at a time and pile up by the thousand: build output, test runs, application logs. A text area is built for editing; the log view is built for appending fast and dropping old lines. Only the lines in view are drawn, so appending 100,000 lines stays responsive.

It is drawn flat: white, a one-pixel frame, black text, and a standard [scroll bar](../widgets) along the right edge. Warnings and errors never rely on color: a **warning** has an outlined triangle in the left margin and bold text, an **error** a filled square and bold text. Plain and info lines have no marker.

![Four steps: lines appended with a warning and an error marked in the margin; a new line scrolling into view as the view follows the tail; the view scrolled up with a Jump to end button at the lower right; and a double-clicked line inverted (Activated, jump to main.rs:22)](/img/screenshots/log-view.png)

```text
  LogView (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
stateDiagram-v2
    [*] --> Following
    Following --> Following: line appended (view scrolls)
    Following --> Scrolled: user scrolls up
    Scrolled --> Scrolled: line appended (view stays)
    Scrolled --> Following: scrolled to the bottom, Jump to end, or End
```

## Creating it

The view never changes its own lines: your application appends them.

```rust checked title="src/build_output.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::log_view::{LogLevel, LogView, LogViewCallbacks};

/// The places the user asked to jump to, as `file:line` text.
#[derive(Debug, Default)]
pub struct Jumps {
    /// The lines double-clicked, in order.
    pub requested: Vec<String>,
}

/// Adds a log view that keeps the latest 10,000 lines of build output.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
///
/// # Returns
///
/// The view's ID.
pub fn build(engine: &mut Engine<Jumps>) -> WidgetId {
    let log = engine.add_widget(LogView::new(10_000).at(10, 10).size(480, 240));

    // A line was double-clicked: remember it, to jump to the file and line it names.
    engine.on_line_activate(log, |jumps, _ui, _id, _number, text| {
        jumps.requested.push(text.trim().to_string());
    });

    log
}

/// Adds a line of build output to the view.
///
/// # Arguments
///
/// * `engine` - The engine holding the view.
/// * `log` - The view.
/// * `line` - The output line.
pub fn push(engine: &mut Engine<Jumps>, log: WidgetId, line: &str) {
    let level = if line.starts_with("error") {
        LogLevel::Error
    } else if line.starts_with("warning") {
        LogLevel::Warning
    } else {
        LogLevel::Plain
    };

    if let Some(view) = engine.widgets().get_as_mut::<LogView>(log) {
        view.append(line, level);
    }
}
```

| Builder | What it sets | Default |
|---|---|---|
| `LogView::new(max_lines)` | The most lines kept (at least 1); older lines are dropped. | (required) |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. | 400 × 200 |
| `.timestamps(show)` | Whether lines appended with a stamp show it before their text. | `false` |
| `.wrap(wrap)` | Whether a line longer than the view continues on the next rows. | `false` |

In a form file, `extra.log_view` takes the common properties and `max_lines` (int, default 10000), `wrap` (bool), and `timestamps` (bool).

## Methods

| Method | What it does |
|---|---|
| `append(text, level)` | Adds a line at the end. Text with line breaks becomes one line per break; empty text is one empty line. Levels are `LogLevel::Plain`, `Info`, `Warning`, and `Error`. |
| `append_stamped(stamp, text, level)` | The same, with a timestamp you supply as text (such as `12:04:31`). The view never reads a clock. |
| `clear()` | Removes every line and follows the tail again. |
| `len()` / `is_empty()` / `max_lines()` / `set_max_lines(n)` | How many lines are kept, and the limit. Lowering the limit drops the oldest lines at once. |
| `get_line(number)` | A line's text and level by its number, or `None` once it has been dropped. |
| `first_number()` | The number of the oldest kept line. Numbers count every line ever appended, so they stay the same as old lines go. |
| `is_following()` / `jump_to_end()` | Whether the view stays at the newest line, and scrolling there. |
| `first_visible()` / `scroll_to(index)` | The first line in view, and scrolling to a line. |
| `selection()` / `select(first, last)` / `select_all()` / `clear_selection()` | The selected lines' numbers. |
| `selected_text()` | The selected lines, one per line: what **Ctrl+C** copies. |
| `set_timestamps(show)` / `set_wrap(wrap)` | The same as the builders, for a view already added. |

Every [common widget method](../widgets) works too. A `foreground`, `background`, or `font` set with `set_style` replaces the text color, the fill, or the font.

## Following the tail

While the view is scrolled to the bottom, each new line scrolls into view. Scroll up (wheel, scroll bar, or keys) and it stops following: new lines are added below without moving what you are reading, and a **Jump to end** button (a framed down arrow) appears at the lower right. Click it, press **End**, or scroll to the bottom to follow again. Lines dropped past `max_lines` while you are scrolled up don't move what is on screen.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a line | Selects it (inverted). |
| Shift-click | Extends the selection from where it started. |
| Double-click a line | Posts `LineActivated`. |
| Wheel or trackpad | Scrolls three lines a step. |
| Up / Down | Moves the selection one line (with **Shift**, extends it). |
| Page Up / Page Down | Moves it a page. |
| Home / End | Selects the first or last line; **End** also follows the tail. |
| Ctrl+A | Selects every line. |
| Ctrl+C | Copies the selected lines to the clipboard. |
| Return | Activates the selected line, as a double-click does. |

A screen reader hears a group named "Log" whose value is the selected lines, or the newest line when none is selected.

## Wrapping and timestamps

With wrapping on, a line longer than the view continues on the next rows, broken after as many characters as fit (measured from the width of a digit, so it is exact for a monospaced font and close for others). With timestamps on, a line appended with `append_stamped` shows its stamp, a space, then its text; copied text includes the stamp.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `LineActivated { id, line, text }` | A line is double-clicked, or Return is pressed on the selected line | `on_line_activate(id, \|state, ui, id, line, text\| ..)` |

It is a [custom event](../events/custom-events.md) whose payload is the struct of the same name; `line` is the line's number (see `first_number`) and `text` its text without the stamp. The callback comes from the `LogViewCallbacks` trait, implemented for `Engine`. (It is `on_line_activate`, not `on_activate`, because `Engine` already has an `on_activate` for the standard `Activated` event.)

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Log View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Output panels in VS Code and Qt Creator, Dear ImGui's console and log examples, plain-text log widgets in Qt. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's Build and Run panel and its assistant activity view use it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
