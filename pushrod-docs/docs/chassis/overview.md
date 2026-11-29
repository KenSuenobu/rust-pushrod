---
sidebar_position: 0
title: Chassis overview
description: Chassis's main window, drawn by Pushrod — the menu bar, the toolbar, and the status bar — and how to open it.
---

# Chassis overview

Chassis is the visual form designer for Pushrod. Its window is a Pushrod application, so it looks and behaves like the applications it designs. Everything in it is drawn by Pushrod: the menus are Pushrod menus, not the operating system's.

![The Chassis window: a menu bar with File, Edit, View, Form, Project, Run, and Help; a toolbar with New, Open, Save, then Undo, Redo, then Run with a play arrow; an empty gray workspace; and a status bar reading contacts.prsc, ContactDialog · 9 widgets, OkButton (Button) x 320 y 230 90 × 28, and Grid 8 px](/img/screenshots/chassis-window.png)

## Opening Chassis

Run `chassis` with no arguments to open the window:

```sh
cargo run -p chassis
```

With a subcommand, `chassis` runs the command-line generator instead (`chassis generate` and `chassis check`; see [Projects and resources](./projects-and-resources.md)).

## The window

```mermaid
flowchart TB
    M["Menu bar<br/>File · Edit · View · Form · Project · Run · Help"]
    T["Toolbar<br/>New Open Save | Undo Redo | Run ▶"]
    W["Workspace<br/>(project drawer, editor, and inspector)"]
    S["Status bar<br/>resource file | form · widgets | selection | grid"]
    M --> T --> W --> S
```

| Area | What it holds |
|---|---|
| **Menu bar** | Every command, grouped into File, Edit, View, Form, Project, Run, and Help. |
| **Toolbar** | The commands used most: **New**, **Open**, **Save**, then **Undo**, **Redo**, then **Run ▶**. |
| **Workspace** | The project drawer, the form editor, and the inspector. |
| **Status bar** | The resource file, the open form and its widget count, the selected widget, and the grid size. |

The window can be resized; the bars keep their height and follow its width.

## Menus

![The Edit menu open: Undo, Redo, a separator, Cut, Copy, Paste, Delete, a separator, and Select All](/img/screenshots/chassis-edit-menu.png)

Click a menu's title to open it, then click an item; or press, drag to the item, and release. **Escape** or a click outside closes the menu.

| Menu | Items |
|---|---|
| **File** | New, Open, Save |
| **Edit** | Undo, Redo, Cut, Copy, Paste, Delete, Select All |
| **View** | Toggle Inspector, Switch Tab |
| **Form** | Bring to Front, Send to Back, Align |
| **Project** | Generate Code, Check Project |
| **Run** | Run |
| **Help** | About Chassis |

Each menu item and its toolbar button run the same command (a Pushrod [action](../events/actions-and-keyboard-shortcuts.md)). In this release the commands are not implemented yet: choosing one shows `<command>: not available yet` at the right of the status bar.

## Status bar

The status bar reads from left to right:

| Field | Example | When there is nothing to show |
|---|---|---|
| Resource file | `contacts.prsc` | `No project` |
| Open form and its widget count | `ContactDialog · 9 widgets` | `No form open` |
| Selected widget: name, type, position, and size | `OkButton (Button)  x 320  y 230  90 × 28` | `No selection` |
| Grid size | `Grid 8 px` | — |

The last part of the bar shows messages from commands. The fields update as soon as the selection changes, moves, or is resized.

## For developers

The window is built by `chassis::app::build`, which returns the application state (`ChassisState`). The designer updates the status bar through:

| Function | Changes |
|---|---|
| `app::set_resource_file(state, cache, Some("contacts.prsc"))` | The resource file. |
| `app::set_open_form(state, cache, Some(OpenForm { name, widgets }))` | The open form. |
| `app::set_selection(state, cache, Some(Selection { name, type_name, x, y, width, height }))` | The selection. |
| `app::set_grid(state, cache, 8)` | The grid size. |

Each command is a `Command` with its own action (`ChassisState::action(command)`). To render the window to an image, as for the screenshots on this page:

```sh
cargo run -p chassis --example screenshot -- chassis-window.png
cargo run -p chassis --example screenshot -- chassis-edit-menu.png --menu 1
```
