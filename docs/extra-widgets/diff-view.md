# Diff view (text and folders): widget roadmap

> **Issue:** [#778](https://github.com/KenSuenobu/rust-pushrod/issues/778) (extra-widgets 7.4) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/diff-view.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Side-by-side and inline comparison of two texts, and of two folders, with change markers and navigation.

Chassis plans a diff view (v3 12.7), File Transfer compares folders, and any app with versions needs one. Built once as a widget, it serves all of them.

*Ideas from:* Meld, WinMerge, KDiff3, KDE's Kompare, the side-by-side and inline diff editors of VS Code and JetBrains IDEs, and the unified output of GNU diff. Names, look, and behavior are Pushrod's own.

## What it does

`DiffView` compares two texts line by line with Myers's algorithm. In each run of differing lines, the first removed line is paired with the first added one as a changed line, and the pair's words (runs of letters and digits, runs of spaces, and each other character) are compared the same way. The lines left over are removed or added. `lines()` gives the result as `LineDiff`s.

It shows the comparison **side by side** (`DiffMode::SideBySide`: old on the left, new on the right, lined up) or **inline** (`DiffMode::Inline`: one column, a changed line as its old version then its new one).

It also compares two **folders**: on disk with `set_folders`, by contents, or from listings the application has with `set_folder_items` (`FolderItem`s with a fingerprint each). Entries are **new**, **missing**, **changed**, or the same; a folder in both is changed when anything inside differs. `entries()` gives the result as `FolderEntry`s in tree order.

Each run of differing lines, or each differing entry (with what a new or missing folder holds), is a **change**. `next_change`, `previous_change`, and `go_to_change` make one current and scroll it into view; F7 and Shift+F7, or Alt+Down and Alt+Up, do the same from the keyboard, and a click on a differing row makes its change current. A **minimap** beside the scroll bar marks every change and what is in view; clicking it scrolls there.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.4: Diff view (text and folders)](../mockups/xw-7.4-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners. Changes never rely on color: `~`, `-`, and `+` beside each differing line, a gray fill, the missing side dithered, changed words inverted, and a black bar on the current change.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ChangeReached { id, change, count }` | The keyboard or a click made a change current | `on_change_reached(id, ..)` |
| `EntryActivated { id, path, change }` | A folder entry was double-clicked, or Return pressed on the current change | `on_entry_activate(id, ..)` |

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

- [x] Side-by-side and inline views mark lines and words correctly
- [x] Next and previous change navigate
- [x] A folder comparison marks every difference in a test tree

## Depends on

None.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/diff_view.rs (new)`, with the text comparison in `diff_view/diff.rs` and the folder comparison in `diff_view/folder.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work. Only the rows in view are drawn.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
