---
sidebar_position: 10.4
title: Diff view
description: "Two texts or two folders compared, side by side or inline: changed lines and changed words marked without relying on color, next and previous change, and a minimap of where the changes are."
---

# Diff view

`DiffView` (module `pushrod_extra_widgets::diff_view`, registered as `extra.diff_view`) compares two texts, or two folders, and marks what differs: for a file's versions, a conflict to look at, a folder about to be synchronized. It is read-only: your application sets what is compared.

Texts are compared line by line with Myers's algorithm, the one `diff` and Git use by default. In each run of differing lines, the first removed line is paired with the first added one as a **changed** line, and the words of the pair are compared the same way, so only what changed in the line is marked. The lines left over are **removed** or **added**.

It is drawn flat: white, a one-pixel frame, a gray header with the two titles, a minimap of changes, and a standard [scroll bar](../widgets) along the right edge. Marks never rely on color: a changed line has a `~` beside its number, a removed one `-`, and an added one `+`; differing lines are gray, the side a line is missing from is dithered, and changed words are inverted.

![Five steps: two versions of main.rs side by side, with changed lines gray, changed words inverted, and the missing side of a removed and an added line dithered; F7 moving to the next change, marked with a bar (ChangeReached); the same comparison inline, each changed line shown as its old then its new version; two folders compared, with new, missing, and changed entries tagged; and a double-clicked entry (EntryActivated)](/img/screenshots/diff-view.png)

```text
  DiffView (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    T["set_texts(old, new)"] --> L["lines: Myers over lines"] --> W["changed lines: Myers over words"] --> R["rows for the mode"]
    F["set_folders / set_folder_items"] --> E["entries: new, missing, changed"] --> R
    R --> C["changes"] --> N["next / previous, minimap"]
```

## Creating it

```rust checked title="src/compare.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::diff_view::{DiffView, DiffViewCallbacks};

/// What the user asked for while comparing.
#[derive(Debug, Default)]
pub struct Compare {
    /// The change shown last, from 0.
    pub change: usize,
    /// The folder entries the user asked to open, by path.
    pub opened: Vec<String>,
}

/// Adds a diff view comparing two versions of a file.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
/// * `old` - The old version's text.
/// * `new` - The new version's text.
///
/// # Returns
///
/// The view's ID.
pub fn build(engine: &mut Engine<Compare>, old: &str, new: &str) -> WidgetId {
    let view = engine.add_widget(
        DiffView::new()
            .at(10, 10)
            .size(640, 300)
            .titles("main.rs (saved)", "main.rs (edited)")
            .texts(old, new),
    );

    // F7, Shift+F7, Alt+Down, Alt+Up, or a click reached a change.
    engine.on_change_reached(view, |compare, _ui, _id, change, _count| {
        compare.change = change;
    });

    // In a folder comparison, an entry was double-clicked: open its two versions.
    engine.on_entry_activate(view, |compare, _ui, _id, path, _change| {
        compare.opened.push(path.to_string());
    });

    view
}
```

| Builder | What it sets | Default |
|---|---|---|
| `DiffView::new()` | An empty comparison of two empty texts. | |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. | 560 × 260 |
| `.titles(old, new)` | The titles over the two sides. | `Old`, `New` |
| `.texts(old, new)` | The two texts compared. | empty |
| `.mode(mode)` | `DiffMode::SideBySide` or `DiffMode::Inline`. | side by side |

In a form file, `extra.diff_view` takes the common properties and `old` and `new` (text), `old_title` and `new_title` (text), and `mode` (`side_by_side` or `inline`).

## Methods

| Method | What it does |
|---|---|
| `set_texts(old, new)` | Compares two texts and shows the result from the top. Lines end at `\n` or `\r\n`; tabs are shown as four spaces. |
| `set_folders(old, new)` | Compares two folders on disk, at every depth. Files are compared by their contents; links are compared by where they point. Returns an `io::Error` if a folder or file can't be read, and then leaves the view as it was. |
| `set_folder_items(old, new)` | Compares two listings you already have, such as a remote server's: `FolderItem::file(path, fingerprint)` and `FolderItem::folder(path)`. Files with equal fingerprints (a hash, or a size and time) are the same. |
| `set_mode(mode)` / `get_mode()` | Side by side or inline. The current change stays current and in view. |
| `set_titles(old, new)` / `get_titles()` | The titles over the two sides. |
| `lines()` | The text comparison, one `LineDiff` per side-by-side row: its `change`, its `old` and `new` line index, and the byte ranges of its changed words (`old_words`, `new_words`). |
| `old_line(i)` / `new_line(i)` | A line of either text, as shown. |
| `entries()` / `is_folders()` | The folder comparison, one `FolderEntry` (`path`, `folder`, `change`) per entry, each folder before what it holds. |
| `change_count()` / `change_rows(n)` | How many changes there are, and the rows one takes. |
| `current_change()` | The change marked with a bar, or `None` until one is reached. |
| `next_change()` / `previous_change()` / `go_to_change(n)` | Make a change current and scroll it into view, with two rows above it. With no current change, next goes to the first and previous to the last. They return `false` when there is nowhere to go. |
| `row_count()` / `first_visible()` / `scroll_to(row)` / `row_at(point)` | The rows in the current mode, and scrolling. |
| `minimap_rect()` | Where the minimap is. |

A `Change` is `Same`, `Added` (an added line, a new entry), `Removed` (a removed line, an entry missing from the new folder), or `Changed` (a changed line, a file whose contents differ, a folder with differences inside it).

## Side by side and inline

Side by side, the old text is on the left and the new one on the right, lined up row by row; a removed line has the right side dithered, an added one the left. Inline, there is one column with both line numbers: a changed line is shown as its old version (`-`) and then its new one (`+`), each with its changed words inverted.

A folder comparison is two trees side by side, or one tree inline. Each differing entry has its mark and a tag at the end of the row: **new**, **missing**, or **changed**. A folder in both whose contents differ is **changed**, so you can see where to look from the top.

## Changes and the minimap

Each run of differing lines is one change. In a folder comparison, each differing entry is one, together with what a new or missing folder holds; a folder that only differs inside isn't a change of its own. The current change has a black bar at its left edge.

The minimap, beside the scroll bar, marks every change in the whole comparison (the current one full width) and outlines what is in view. Click it to scroll there.

Texts more than 2,000 edits apart are shown as every differing line removed and then every new line added, so an unrelated pair of huge texts can't take unbounded time.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a differing row | Makes its change current and posts `ChangeReached`. |
| Double-click a folder entry | Posts `EntryActivated`. |
| Click the minimap | Scrolls there. |
| Wheel or trackpad | Scrolls three rows a step. |
| F7 / Alt+Down | Goes to the next change, posting `ChangeReached`. |
| Shift+F7 / Alt+Up | Goes to the previous change. |
| Up / Down, Page Up / Page Down, Home / End | Scroll. |
| Return | In a folder comparison, activates the current change's entry. |

A screen reader hears a group named "Comparison" whose value is, for example, `Change 2 of 5`, or `No differences`.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ChangeReached { id, change, count }` | A change became current through the keyboard or a click | `on_change_reached(id, \|state, ui, id, change, count\| ..)` |
| `EntryActivated { id, path, change }` | A folder entry was double-clicked, or Return was pressed on the current change | `on_entry_activate(id, \|state, ui, id, path, change\| ..)` |

Both are [custom events](../events/custom-events.md) whose payload is the struct of the same name; the callbacks come from the `DiffViewCallbacks` trait, implemented for `Engine`. The methods `next_change` and the like, called by your application, post nothing.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Diff View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Meld, WinMerge, KDiff3, KDE's Kompare, the side-by-side and inline diff editors of VS Code and JetBrains IDEs, and the unified output of GNU diff. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis v3's diff view (12.7) and File Transfer's folder comparison (4.2) use it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
