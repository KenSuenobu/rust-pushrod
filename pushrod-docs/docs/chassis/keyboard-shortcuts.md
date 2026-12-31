---
sidebar_position: 2
title: Keyboard shortcuts
description: Every Chassis command with its menu, toolbar button, and keyboard shortcut, when each one applies, and the command palette.
---

# Keyboard shortcuts

Every command in Chassis can be reached from its menu and from its keyboard shortcut, and the most used ones from the toolbar too. The keys are the ones you know from Delphi and VS Code. A menu shows each command's shortcut on the right of its item.

## Shortcuts

On Windows and Linux the command key is **Ctrl**; on macOS it is **Cmd** (the screenshots on this page were taken on Linux).

| Command | Menu | Toolbar | Windows and Linux | macOS | Applies when |
|---|---|---|---|---|---|
| New | File | New | **Ctrl+N** | **Cmd+N** | always |
| Open | File | Open | **Ctrl+O** | **Cmd+O** | always |
| Save | File | Save | **Ctrl+S** | **Cmd+S** | a project is open |
| Quit | File | | **Ctrl+Q** | **Cmd+Q** | always; asks to save unsaved changes first |
| Undo | Edit | Undo | **Ctrl+Z** | **Cmd+Z** | there is a change to undo (in the Code tab, a change to the code) |
| Redo | Edit | Redo | **Ctrl+Y** | **Shift+Cmd+Z** | there is an undone change to redo (in the Code tab, in the code) |
| Cut | Edit | | **Ctrl+X** | **Cmd+X** | a widget is selected, in the Designer |
| Copy | Edit | | **Ctrl+C** | **Cmd+C** | a widget is selected, in the Designer |
| Paste | Edit | | **Ctrl+V** | **Cmd+V** | a form is open, in the Designer |
| Delete | Edit | | **Del** | **Del** | a widget is selected, in the Designer |
| Duplicate | Edit | | **Ctrl+D** | **Cmd+D** | a widget is selected, in the Designer ([Clipboard and undo](./designing-forms.md#clipboard-and-undo)) |
| Select All | Edit | | **Ctrl+A** | **Cmd+A** | the open form has widgets, in the Designer, where it is not implemented yet: it shows `Select All: not available yet` |
| Find in Project… | Edit | | **Ctrl+Shift+F** | **Shift+Cmd+F** | a project is open ([Find in project](./overview.md#find-in-project)) |
| Toggle Inspector | View | | **F4** | **F4** | always |
| Toggle Output | View | | | | always ([The output panel](./getting-started.md#the-output-panel)) |
| Switch Tab | View | | **F12** | **F12** | a form is open |
| Show Grid, Larger Grid, Smaller Grid | View | | | | a form is open |
| Bring to Front | Form | | | | a widget is selected |
| Send to Back | Form | | | | a widget is selected |
| Tab Order | Form | | | | a form is open ([Containers, z-order, and tab order](./designing-forms.md#tab-order)) |
| Preview | Form | | **Ctrl+R** | **Cmd+R** | a form is open ([Previewing the form](./designing-forms.md#previewing-the-form)) |
| Check Accessibility | Form | | | | a project is open ([Accessibility and usability checks](./designing-forms.md#accessibility-and-usability-checks)) |
| Align Left, Align Right, Align Top, Align Bottom, Align Centers, Align Middles | Form | | | | two or more widgets are selected ([Snapping and alignment](./designing-forms.md#snapping-and-alignment)) |
| Make Same Width, Make Same Height | Form | | | | two or more widgets are selected |
| Distribute Horizontally, Distribute Vertically | Form | | | | three or more widgets are selected |
| Orphaned Handlers… | Form | | | | a form is open ([Orphaned handlers](./events-and-code.md#orphaned-handlers)) |
| Recipes… | Form | | | | a form is open; also the **Recipes…** button on the Code tab ([Handler recipes](./handler-recipes.md)) |
| Add Form…, Add Menu…, Add String…, Add Image…, Add Icon…, Add File… | Project | | | | a project is open |
| Add Derived Form… | Project | | | | a form is open ([Form inheritance](./designing-forms.md#form-inheritance)) |
| Rename… | Project | | **F2** | **F2** | a resource is selected in the project drawer |
| Duplicate, Delete Resource…, Copy ID Constant | Project | | | | a resource is selected in the project drawer |
| Generate Code | Project | | | | a project is open |
| Check Project | Project | | | | a project is open |
| Project Settings… | Project | | | | a project is open, and nothing is being built or run ([File chooser](./projects-and-resources.md#file-chooser)) |
| Package as Flatpak | Project | | | | a project is open, and nothing is being built or run ([Packaging for Linux](./packaging-for-linux.md)) |
| Check Flatpak Permissions | Project | | | | a project is open, and nothing is being built or run ([Packaging for Linux](./packaging-for-linux.md)) |
| Run | Run | Run ▶ | **F5** | **F5** | a project is open, and nothing is being built or run ([Build and run](./getting-started.md#build-and-run)) |
| Stop | Run | | **Shift+F5** | **Shift+F5** | a build or the application is running |
| Pick Widget | Run | | **Ctrl+Shift+C** | **Cmd+Shift+C** | the application runs with the devtools agent ([Live inspector](./live-inspector.md#pick-a-widget)) |
| Performance | Run | | | | the application runs with the devtools agent ([Performance](./live-inspector.md#performance)) |
| SDL2, SDL3 | Run | SDL2, SDL3 | | | a project is open, and nothing is being built or run; the project's backend is the one checked ([Choosing the backend](./getting-started.md#choosing-the-backend-sdl2-or-sdl3)) |
| Debug in IDE | Run | Debug in VS Code, Debug in RustRover | | | a project is open, and there is a preferred IDE ([Debugging](./debugging.md#open-in-your-ide)) |
| Open in IDE | Run | above the code | **Ctrl+Alt+O** | **Cmd+Option+O** | the Code tab is showing, and there is a preferred IDE ([Debugging](./debugging.md#open-in-your-ide)) |
| Debug Settings… | Run | | | | a project is open, and nothing is being built or run ([Debugging](./debugging.md)) |
| About Chassis | Help | | | | always |
| Command palette | | | **Ctrl+Shift+P** | **Ctrl+Shift+P** | always |
| Nudge the selection one grid step | | | **Arrow keys** | **Arrow keys** | widgets are selected on the design surface, and it has the keyboard |
| Nudge the selection one pixel | | | **Shift+arrow keys** | **Shift+arrow keys** | widgets are selected on the design surface, and it has the keyboard |
| Turn snapping off while dragging | | | hold **Alt** | hold **Option** | a widget or palette type is being dragged over the form |
| Cancel placing a widget | | | **Escape** | **Escape** | a palette type is being dragged, or was clicked and not yet placed ([Placing widgets](./designing-forms.md#placing-widgets)) |
| Select the parent | | | **Escape** | **Escape** | a widget is selected on the design surface, and nothing is being placed or dragged ([The breadcrumb](./designing-forms.md#the-breadcrumb)) |
| Column Layout, Row Layout, Form Layout, No Layout, Suggest a Layout | Form | | | | a form is open ([Layout managers](./designing-forms.md#layout-managers)) |
| Import Form… | File | | | | a project is open ([Import forms](./import-forms.md)) |

In the **Code** tab, the keys for Cut, Copy, Paste, Delete, and Select All work on the code instead (see [Events and code](./events-and-code.md#undo-and-the-clipboard)).

A command that does not apply is dimmed in its menu, on the toolbar, and in the command palette, and its shortcut does nothing. As soon as you open a project, open a form, or select a widget, the commands that need it come on.

```mermaid
flowchart LR
    change[Open a project or form, select a widget, or undo] --> applies[Each command checks whether it applies]
    applies --> menu[Menu item]
    applies --> tool[Toolbar button]
    applies --> key[Keyboard shortcut]
    applies --> palette[Command palette entry]
```

## Command palette

[In a browser](./in-the-browser.md#keys), **New**, **Try It**, **Switch Tab**, and the command palette have other keys.

Press **Ctrl+Shift+P** to open the command palette just below the menu bar. It lists every command with its menu and its shortcut.

![The command palette open below the menu bar: a search field, then New, Open, Save, Undo, Redo, Cut, Copy, Paste, Delete, and Duplicate, each with its menu on the left and its shortcut on the right; Undo and Redo are dimmed](/img/screenshots/chassis-command-palette.png)

- **Type** a few letters of a command's name to narrow the list: `tog ins` finds **Toggle Inspector**.
- **Up** and **Down** move the selection; **Return** runs the selected command and closes the palette.
- **Escape**, or a click outside the palette, closes it without running anything.
- Commands that do not apply are dimmed; **Return** on one does nothing.
- With nothing typed, the commands you ran most recently come first.

## For developers

The commands live in `chassis::commands`:

| Item | Does |
|---|---|
| `Command` | Every command; `Command::ALL` lists them in menu order. |
| `Command::label()` | The name the menu, the toolbar, and the palette show. |
| `Command::shortcut()` | The command's `Shortcut` for the platform, or `None`. |
| `Command::category()` | The title of the command's menu, shown in the palette. |
| `Command::applies(&context)` | Whether the command can run, from a `CommandContext` (project open, form open, widget count, selection, undo and redo, whether the Code tab is active, whether a build or the application is running). |
| `update_enabled(host, actions, &context)` | Enables the actions of the commands that apply and disables the rest. |
| `MENUS`, `TOOLBAR` | The menu bar's menus and the toolbar's groups. |

`chassis::app::build` registers one Pushrod [action](../events/actions-and-keyboard-shortcuts.md) per command with its shortcut, binds the menu items and toolbar buttons to it, and adds the [command palette](../extra-widgets/command-palette.md) (`ChassisState::ids.palette`, opened by the action `ChassisState::palette_action`). `app::set_resource_file`, `app::set_open_form`, `app::set_selection`, and `app::set_history` update the status bar and call `update_enabled`, so the designer never enables a command by hand.
