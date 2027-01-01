---
sidebar_position: 0
title: Chassis overview
description: Chassis's main window, drawn by Pushrod — the menu bar, the toolbar, the three-pane workspace, and the status bar — and how to open it.
---

# Chassis overview

Chassis is the visual form designer for Pushrod. Its window is a Pushrod application, so it looks and behaves like the applications it designs. Everything in it is drawn by Pushrod: the menus are Pushrod menus, not the operating system's.

![The Chassis window: a menu bar with File, Edit, View, Form, Project, Run, Tools, and Help; a toolbar with New, Open, Save, then Undo, Redo, then Run with a play arrow, then SDL2 and SDL3; the project drawer on the left, with contacts.prsc and its forms, menus, strings, images, and icons above the widget palette; ContactDialog on the design surface in the middle, under the Designer and Code tabs, with its OK button selected; the inspector on the right, listing the button's properties; and a status bar reading contacts.prsc, ContactDialog · 10 widgets, OkButton (Button) x 320 y 220 90 × 28, and Grid 8 px](/img/screenshots/chassis-window.png)

## Where to start

New to Chassis? Follow the [tutorial](./getting-started.md#tutorial-build-a-page-of-the-showcase): it builds a page of the Pushrod Showcase, from an empty project to a running application.

| Page | What it covers |
|---|---|
| [Getting started with Chassis](./getting-started.md) | The tutorial; creating, running, opening, and saving projects |
| [Projects and resources](./projects-and-resources.md) | The project's files; strings, images, icons, and files; the command line |
| [Designing forms](./designing-forms.md) | Placing, moving, and aligning widgets; containers and layouts; undo |
| [Keyboard shortcuts](./keyboard-shortcuts.md) | Every command and its keys; the command palette |
| [The inspector](./inspector.md) | Properties, names, and behavior |
| [Events and code](./events-and-code.md) | Handlers and the Code tab |
| [The code editor](./code-editor.md) | The editor's keys, find, and highlighting |
| [Packaging for Linux (Flatpak)](./packaging-for-linux.md) | One file that installs on any Linux desktop; which of the user's files it may see |
| [Chassis in the browser](./in-the-browser.md) | The experimental web build: what works in a page, and what differs |

## Installing Chassis

There are two ways to get Chassis. You don't need to clone the repository for either of them.

**With Cargo.** The crate is called `pushrod-chassis` on crates.io, because the name `chassis` belongs to another crate. It installs a program called `chassis`:

```sh
cargo install pushrod-chassis
```

Building it needs SDL2, SDL2_ttf, and SDL2_image, installed as your platform's [installation guide](../getting-started/installation.md) describes. The library inside the crate is still called `chassis`, so code that uses it writes `use chassis::...`.

**As a download.** Every [GitHub release](https://github.com/KenSuenobu/rust-pushrod/releases) has a Chassis build for each platform, with the SDL libraries it needs packed beside it, so nothing else has to be installed:

| Platform | Archive | Notes |
|---|---|---|
| Linux (x86-64) | `chassis-X.Y.Z-x86_64-linux.tar.gz` | Built on Ubuntu 24.04: needs glibc 2.39 or newer, and the system's display, audio, and GPU libraries |
| macOS (Apple silicon) | `chassis-X.Y.Z-aarch64-macos.tar.gz` | Not notarized: run `xattr -dr com.apple.quarantine chassis-X.Y.Z-aarch64-macos` once before the first start |
| macOS (Intel) | `chassis-X.Y.Z-x86_64-macos.tar.gz` | As for Apple silicon |
| Windows (x64) | `chassis-X.Y.Z-x86_64-windows.zip` | `chassis.exe` with `SDL2.dll`, `SDL2_ttf.dll`, and `SDL2_image.dll` beside it |

Unpack the archive and run `chassis` (`chassis.exe` on Windows) from its folder. On Linux and macOS, keep the `lib` folder next to `chassis`: that is where it looks for the SDL libraries.

```mermaid
flowchart LR
    merge["Version bump<br/>merged to main"] --> publish["crates.io:<br/>pushrod-chassis"]
    merge --> tag["Tag vX.Y.Z and<br/>GitHub release"]
    tag --> builds["Linux, macOS, Windows builds<br/>with SDL packed in"]
    builds --> assets["Attached to<br/>the release"]
```

Chassis's icons are compiled into the program (the `chassis::assets` module), so a downloaded or installed `chassis` doesn't need a copy of the source tree.

## Opening Chassis

Run `chassis` with no arguments to open the window:

```sh
chassis
```

From a clone of the repository, run it with Cargo instead:

```sh
cargo run -p pushrod-chassis
```

With a subcommand, `chassis` runs the command-line generator instead (`chassis generate`, `chassis check`, and `chassis import`; see [Projects and resources](./projects-and-resources.md); and `chassis doctor` and `chassis package flatpak`; see [Packaging for Linux](./packaging-for-linux.md#command-line)).

## The window

```mermaid
flowchart TB
    M["Menu bar<br/>File · Edit · View · Form · Project · Run · Help"]
    T["Toolbar<br/>New Open Save | Undo Redo | Run ▶ SDL2 SDL3"]
    W["Workspace<br/>(project drawer, editor, and inspector)"]
    S["Status bar<br/>resource file | form · widgets | selection | grid"]
    M --> T --> W --> S
```

| Area | What it holds |
|---|---|
| **Menu bar** | Every command, grouped into File, Edit, View, Form, Project, Run, and Help. |
| **Toolbar** | The commands used most: **New**, **Open**, **Save**, then **Undo**, **Redo**, then **Run ▶** with the project's backend, **SDL2** or **SDL3**, beside it. |
| **Workspace** | The project drawer, the form editor, and the inspector (see [The workspace](#the-workspace)). |
| **Status bar** | The resource file, the open form and its widget count, the selected widget, and the grid size. |

The window can be resized; the bars keep their height and follow its width.

## The workspace

The workspace shows the project, the form, and the selected widget's details side by side:

| Pane | Where | Opens at | Narrowest |
|---|---|---|---|
| **Project drawer** | Left, split into **Project** (top) and **Palette** (below) | 250 px wide; Project 210 px tall | 180 px wide; Project 80 px, Palette 120 px tall |
| **Editor** | Center | Whatever width the other panes leave | 320 px |
| **Output panel** | Below the editor, collapsed until you run the project | 160 px tall | 80 px tall |
| **Inspector** | Right | 280 px wide | 200 px |

```mermaid
flowchart LR
    subgraph drawer[Project drawer]
        direction TB
        project[PROJECT] --- palette[PALETTE]
    end
    subgraph center[Center]
        direction TB
        editor[Editor] --- output[OUTPUT]
    end
    drawer --- center --- inspector[INSPECTOR]
```

- **Drag a divider** to resize the panes on either side of it. A pane stops at its narrowest width.
- **Double-click a divider** to collapse the drawer, the inspector, Project, the Palette, or the output panel (the smaller pane beside the divider); double-click it again to restore the pane at its earlier size. The editor never collapses.
- **Press F4**, or choose **View ▸ Toggle Inspector**, to hide the inspector; the editor takes its width. Press **F4** again to bring it back.
- **Choose View ▸ Toggle Output** to open or collapse the [output panel](./getting-started.md#the-output-panel), which shows what a build and the running application print.
- **Resize the window** and the editor takes the extra width and height, and the Palette the drawer's extra height; the drawer, the inspector, Project, and the output panel keep their size.
- **Scroll Project, the Palette, or the inspector** when what they hold does not fit. A vertical scroll bar appears by itself as soon as the expanded sections (or, in the inspector, the property rows) are taller than the pane, and disappears once they fit again. The wheel and the scroll bar scroll them; the captions, the file name, the search field, and the inspector's tabs stay at the top.

![The Chassis window with the inspector hidden: the editor reaches the right-hand edge of the window](/img/screenshots/chassis-no-inspector.png)

The Designer tab shows the open form on the design surface (see [Designing forms](./designing-forms.md)). The Code tab shows its handler file (see [Events and code](./events-and-code.md)).

## Find in project

To find where a string, a widget, or a handler is used without opening everything, press **Ctrl+Shift+F** (**Shift+Cmd+F** on macOS) or choose **Edit ▸ Find in Project…**. The search panel opens below the editor, in the output panel's place, with the cursor in its query field. It needs an open project.

```text
SEARCH · 3 results   [ contact                                   ]      [Close]
FORMS · 1
  ContactDialog ▸ NameLabel  text: Contact name
RESOURCES · 1
  String NAME_LABEL: Contact name
CODE · 1
  src/forms/contact_dialog.rs:12  let greeting = "Hello, Contact";
```

![The search panel below the editor: the query contact, the caption SEARCH · 8 results, and the results under the FORMS and RESOURCES headings](/img/screenshots/chassis-find-in-project.png)

One query searches the whole project as you type, ignoring upper and lower case:

| Group | What is searched | Choosing a result |
|---|---|---|
| **FORMS** | Each form's name; in every form, each widget's name and the value of each of its properties. A property that refers to a string, an image, or an icon matches what it shows: the string's text, the image's or icon's name. | Opens the form in the Designer with the widget selected. |
| **RESOURCES** | The names of the menus, strings, images, icons, and files, and the text of each string. | Opens the resource's editor; a string is selected in the string table. |
| **CODE** | Every line of each form's handler file, as the Code tab has it, unsaved edits included. | Opens the form in the Code tab, with the cursor at the match. |

- **The results are grouped** under one heading per group, which counts them, and the caption counts them all (`SEARCH · 3 results`). A search lists at most 1,000 results; the caption then reads `SEARCH · 1000+ results`.
- **Click a result** to open its source. The panel stays open for the next one. If the project changed since the search and the source is gone, the status bar says so; search again.
- **Opening the panel again** searches the project as it is now.
- **Close** brings the output back, and collapses the pane again if it was collapsed when the search opened. **Run ▸ Run** and **View ▸ Toggle Output** bring the output back too.

```mermaid
flowchart LR
    key[Ctrl+Shift+F] --> panel[Search panel]
    panel --> query[Type a query]
    query --> forms[FORMS]
    query --> resources[RESOURCES]
    query --> code[CODE]
    forms -->|click| designer[Designer, widget selected]
    resources -->|click| editor[Resource editor]
    code -->|click| codetab[Code tab, at the line]
```

## Workspace settings

Chassis remembers how you left it, so restarting brings the same workspace back:

- **The window's size.** The window opens at the size it had when you closed it. Its position is not saved: the window opens centered.
- **The panes.** The width of the drawer and the inspector, the height of Project and the output panel, and which of them are collapsed.
- **The last project.** Chassis reopens it at start. If it was moved or deleted, Chassis starts empty and forgets it.
- **Each project's form and tab.** A project opens with the form you had open and the Designer or Code tab you were on.
- **The editor theme.** The Code tab's colors, chosen in **View ▸ Editor Theme** (see [Editor themes](./events-and-code.md#editor-themes)). This one is saved as soon as you choose it.
- **The assistant settings.** Whether AI assistants may connect, where Chassis listens for them, and their token (see [Working with an AI assistant](./assistant.md#where-the-settings-live)). These are saved as soon as you change them.
- **The debugging settings.** The preferred IDE, which IDEs get debug configurations, and VS Code's debugger, chosen in **Run ▸ Debug Settings…** (see [Debugging](./debugging.md#debug-settings)). These are saved as soon as you click **OK**.
- **The hot reload settings.** When a change goes to the running application (Off, On save, or Live), and whether a change that needs it rebuilds the application at once, chosen in **Run ▸ Debug Settings…** (see [Hot reload](./hot-reload.md#saving-to-the-running-application)).
- **Recent projects.** **File ▸ Open Recent** lists the last eight projects you opened, newest first. Choose one to open it; like **Open**, it first asks to save unsaved changes. A project that can no longer be opened is dropped from the list.

Chassis saves them when it closes (**File ▸ Quit** or the window's close button), in a file named `settings.json` in your configuration folder, never in the project:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/chassis` |
| Windows | `%APPDATA%\chassis` |
| Linux and others | `$XDG_CONFIG_HOME/chassis`, or `~/.config/chassis` |

Set the `CHASSIS_CONFIG_DIR` environment variable to use another folder. Delete `settings.json` to start fresh. A missing or damaged file is the same as no file.

```mermaid
flowchart LR
    start[Chassis starts] --> load[Read settings.json]
    load --> window[Open at the saved size and pane layout]
    load --> last[Reopen the last project]
    last --> form[Its form and tab]
    quit[Quit or close the window] --> save[Write settings.json]
```

## Designer and Code tabs

Each form has a visual side and a code side. A strip of tabs above the editor shows them: **Designer** (the form as it looks) and **Code** (its handler file). On the right of the strip are the open form's name and the reminder **F12 switches**. While the Code tab shows, a **Recipes…** button follows the tabs (see [Handler recipes](./handler-recipes.md)).

![The Code tab shown: the Code tab is white and raised, the Designer tab gray beside it, the Recipes… button after them, ContactDialog F12 switches on the right of the strip, and below them the handler file with its generated lines shaded](/img/screenshots/chassis-code-tab.png)

- **Click a tab**, **press F12** (as in Delphi), or choose **View ▸ Switch Tab** to switch between Designer and Code. F12 and the menu need an open form.
- **Double-click a widget** in the Designer to go to the handler of its default event in the Code tab (see [Events and code](./events-and-code.md#create-or-open-a-handler)).
- **Each tab keeps its place.** The Designer keeps its selection and scroll position, and the Code tab its caret and scroll position, so switching back and forth never loses your place.
- **Opening another form keeps the active tab**: working in Code, the next form opens in Code too. Coming back to a form finds both its tabs where you left them.

```mermaid
stateDiagram-v2
    [*] --> Designer
    Designer --> Code: F12 or click Code
    Code --> Designer: F12 or click Designer
    Designer --> Designer: open another form
    Code --> Code: open another form
```

### Built on Pushrod's design mode

The Designer shows the real form, built from real widgets, and puts it in Pushrod's **design mode**: a click selects a widget instead of pressing it, a drag moves or resizes it, and every change is an undoable edit. Design mode is part of the `pushrod` crate, so your own tools can use it too. See [Design-mode hooks for Chassis](../forms/design-mode-hooks-for-chassis.md).

```mermaid
flowchart LR
    P["Pointer on the design surface"] --> D["Pushrod design mode"]
    D --> S["Selection, outline and handles"]
    D --> E["DesignEdit on the undo stack"]
    E --> C["DesignChanged: Chassis updates the inspector"]
```

## Menus

![The Edit menu open: Undo and Redo dimmed, a separator, Cut, Copy, Paste, Delete, a separator, and Select All, each with its shortcut on the right](/img/screenshots/chassis-edit-menu.png)

Click a menu's title to open it, then click an item; or press, drag to the item, and release. **Escape** or a click outside closes the menu.

| Menu | Items |
|---|---|
| **File** | New, Open, Open Recent, [New Form from Struct…](./form-from-struct.md), [Import Form…](./import-forms.md), Save, Quit |
| **Edit** | Undo, Redo, Cut, Copy, Paste, Delete, Duplicate, Select All, [Find in Project…](#find-in-project) |
| **View** | Toggle Inspector, Toggle Output, Switch Tab, Show Grid, Larger Grid, Smaller Grid, Preview Language ▸ (see [Languages](./projects-and-resources.md#languages)), Editor Theme ▸ (see [Editor themes](./events-and-code.md#editor-themes)) |
| **Form** | Bring to Front, Send to Back, Tab Order, Preview, [Check Accessibility](./designing-forms.md#accessibility-and-usability-checks), Column Layout, Row Layout, Form Layout, No Layout, [Suggest a Layout](./import-forms.md#suggest-a-layout), Align Left, Align Right, Align Top, Align Bottom, Align Centers, Align Middles, Make Same Width, Make Same Height, Distribute Horizontally, Distribute Vertically, Orphaned Handlers…, Recipes… |
| **Project** | Generate Code, Check Project, Project Settings… (see [File chooser](./projects-and-resources.md#file-chooser)), Package as Flatpak, Check Flatpak Permissions (see [Packaging for Linux](./packaging-for-linux.md)) |
| **Run** | Run, Stop, Pick Widget (see [Live inspector](./live-inspector.md)), Performance (see [Performance](./live-inspector.md#performance)), SDL2, SDL3, Debug Settings… (see [Debugging](./debugging.md)) |
| **Tools** | Assistant ▸ Allow Connections, Connect…, Activity…, Settings… (see [Working with an AI assistant](./assistant.md#letting-an-assistant-connect)), and Chat…, New Chat, Remove Chat Key (see [Chatting inside Chassis](./assistant.md#chatting-inside-chassis)) |
| **Help** | About Chassis |

Each menu item, its toolbar button, its keyboard shortcut (shown on the right of the menu item), and its entry in the command palette (**Ctrl+Shift+P**) run the same command (a Pushrod [action](../events/actions-and-keyboard-shortcuts.md)). A command that does not apply is dimmed everywhere and its shortcut does nothing: **Save** needs an open project, **Cut** a selected widget. See [Keyboard shortcuts](keyboard-shortcuts.md) for every shortcut and when each command applies.

**File ▸ New**, **Open**, and **Save** create, open, and save projects (see [Getting started with Chassis](./getting-started.md)). **File ▸ Quit** (**Ctrl+Q**, **Cmd+Q** on macOS), at the bottom of the menu below a separator line, ends Chassis; like closing the window, it first asks to save a project with unsaved changes. **View ▸ Toggle Inspector** (**F4**) shows or hides the inspector. **Run ▸ Run** (**F5**) builds and launches the project, and **Stop** (**Shift+F5**) ends it (see [Build and run](./getting-started.md#build-and-run)). **Generate Code**, **Check Project**, **About Chassis**, and, outside the Code tab, **Select All** are not implemented yet: choosing one shows `<command>: not available yet` at the right of the status bar.

## Status bar

The status bar reads from left to right:

| Field | Example | When there is nothing to show |
|---|---|---|
| Resource file | `contacts.prsc` | `No project` |
| Open form and its widget count | `ContactDialog · 10 widgets` | `No form open` |
| Selected widget: name, type, position, and size | `OkButton (Button)  x 320  y 220  90 × 28` | `No selection` |
| Grid size | `Grid 8 px` | — |

In the Code tab, the fields after the resource file are the handler file, the caret's line and column, and the language (see [Events and code](./events-and-code.md#the-status-bar)).

The last part of the bar shows messages from commands. The fields update as soon as the selection changes, moves, or is resized.

## For developers

The window is built by `chassis::app::build`, which returns the application state (`ChassisState`). The designer updates the status bar, and enables or disables the commands to match, through these functions. `host` is the `Engine` while setting up, or the `Ui` handle inside a callback:

| Function | Changes |
|---|---|
| `app::set_resource_file(state, host, Some("contacts.prsc"))` | The resource file. |
| `app::set_open_form(state, host, Some(OpenForm { name, widgets }))` | The open form. |
| `app::set_selection(state, host, Some(Selection { name, type_name, x, y, width, height }))` | The selection. |
| `app::set_history(state, host, can_undo, can_redo)` | Whether Undo and Redo apply. |
| `app::set_grid(state, cache, 8)` | The grid size. |

Each command is a `chassis::commands::Command` with its own action (`ChassisState::action(command)`); see [Keyboard shortcuts](keyboard-shortcuts.md#for-developers).

The workspace is built by `chassis::workspace::build`; its widgets are in `ChassisState::ids.workspace` (a `WorkspaceIds`: the outer `split`, the `drawer` split, and the `project`, `palette`, `editor`, and `inspector` panes, which later features add their widgets to). The panes' opening and narrowest sizes are the constants `DRAWER_W`, `DRAWER_MIN`, `EDITOR_MIN`, `INSPECTOR_W`, `INSPECTOR_MIN`, `PROJECT_H`, `PROJECT_MIN`, and `PALETTE_MIN`.

The Project and Palette sections sit in a scroller: a `Container` (`ContentSize::FollowWidth { fit_height: true }`, `ScrollBars::Auto`) whose content is stacked by `workspace::SectionStack`. Its ID is `ProjectDrawerIds::scroller` and `WidgetPalette::scroller`.

| Function | Does |
|---|---|
| `workspace::toggle_inspector(cache, &state.ids.workspace)` | Hides the inspector, or shows it again, as **F4** does. |

The tabs are built by `chassis::editor_tabs::build` into the editor pane; their widgets are in `ChassisState::ids.editor_tabs` (an `EditorTabIds`: the `tabs` view, the `designer` and `code` pages, which the designer and the code editor add their widgets to, and the `label`). The model is `ChassisState::editor`, an `EditorTabs`:

| Item | Does |
|---|---|
| `EditorTabs::active()`, `select(tab)`, `switch()` | The active `EditorTab` (`Designer` or `Code`); `switch` is what **F12** does. |
| `EditorTabs::open_form(Some(name))` | Opens a form, keeping the active tab; `app::set_open_form` calls it. |
| `EditorTabs::views()`, `views_mut()` | The open form's `FormViews`: the `designer` (`DesignerView`: `selected`, `scroll`) and the `code` (`CodeView`: `caret`, `scroll`). The designer and the code editor keep them up to date; `app::set_selection` records the Designer selection. |
| `editor_tabs::show(cache, &state.ids.editor_tabs, &state.editor)` | Makes the tab view and the label match the model. |
| `workspace::inspector_visible(cache, &state.ids.workspace)` | Says whether the inspector is showing. |

The settings are `chassis::settings::Settings` (`ChassisState::settings`; `Settings::load()` reads the file, and `Settings::default()` has no path, so it saves nothing, as in tests). `app::restore_session(&mut state, &mut engine)` applies the saved panes and reopens the last project after `app::build`, and `app::save_settings(&mut state, cache)` collects the window, the panes, and the open project's form and tab, and writes the file; Quit and closing the window call it. `settings::capture_layout` and `settings::restore_layout` read and apply the `PaneLayout`.

To render the window to an image, as for the screenshots on this page:

```sh
cargo run -p pushrod-chassis --example screenshot -- chassis-window.png
cargo run -p pushrod-chassis --example screenshot -- chassis-edit-menu.png --menu 1
cargo run -p pushrod-chassis --example screenshot -- chassis-no-inspector.png --no-inspector
cargo run -p pushrod-chassis --example screenshot -- chassis-command-palette.png --palette
cargo run -p pushrod-chassis --example screenshot -- chassis-code-tab.png --code
```

The example's own documentation lists the options for every other Chassis screenshot on this site, including the tutorial's (`--tutorial create`, `design`, `code`, or `run`).
