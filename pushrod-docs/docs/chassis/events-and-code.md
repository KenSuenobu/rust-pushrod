---
sidebar_position: 7
title: Events and code
description: Right-click or double-click a widget in Chassis to create or open its event handler; and the Code tab, which edits a form's event handlers, keeps the generated lines read-only, and selects the widget whose handler the caret is in; and what happens to the handlers of a widget you rename or delete.
---

# Events and code

A form's event handlers live in its **handler file**, `src/forms/<form>.rs`: `ContactDialog` is `src/forms/contact_dialog.rs`. The **Code** tab edits that file inside Chassis. **Press F12** or **click Code** to open it.

![The Code tab with contact_dialog.rs: the header comment and the first and last line of each handler are shaded, the caret is on line 12 in the empty body of the new on_ok_button_focus_gained, the inspector shows OkButton with its Events tab, listing every event with a dot and the handler's name beside those that have code, and the status bar reads contacts.prsc with an asterisk, contact_dialog.rs, Ln 12, Col 5, Rust, Generated lines are read-only](/img/screenshots/chassis-code-tab.png)

The code is highlighted as Rust, with line numbers. Editing works as in any code editor; see [The code editor](./code-editor.md) for its keys, find, and indenting.

## Create or open a handler

**Double-click a widget** in the Designer. Chassis switches to the Code tab with the caret in the handler of the widget's **default event**: `Clicked` for a button, `Toggled` for a check box, `TextChanged` for a text field, `ValueChanged` for a slider, `SelectionChanged` for a list.

- **The handler exists:** it opens, with the caret at the first code in its body. It is never added twice.
- **It does not exist:** Chassis adds it after the widget's other handlers, or at the end of the file, with the caret in its empty body.

```rust
use crate::AppState;
use pushrod::engine::Ui;

pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // write your code here
}
```

The new handler compiles as it is. Chassis adds the `use` lines it needs, and uses yours if the file has them already. The next **Save** wires it to the widget.

**Undo** (**Ctrl+Z**) right after takes away the handler and its `use` lines in one step. The next save then leaves it out of the wiring too.

### Parameters

Every handler gets `state`, your application's state, and `ui`, which changes the window. Some get more:

| Event | Also gets |
|---|---|
| `Toggled` | `checked: bool` |
| `KeyPressed` | `key: Key, modifiers: Modifiers` |
| `FocusGained`, `FocusLost` | `focused: bool` |
| `PointerEntered`, `PointerExited` | `hovered: bool` |

`FocusGained` and `FocusLost` share **one handler**, which runs for both: `focused` says which. Whichever you choose first names it, and choosing the other opens the same handler. `PointerEntered` and `PointerExited` work the same way, with `hovered`.

### When no handler is added

The status bar says why:

| Status bar | What to do |
|---|---|
| `pushrod.panel has no default event` | The widget (here, the form itself) has no default event to open. |
| `Name the widget first: its handlers are named after it` | Give the widget a name in the [inspector](./inspector.md#names-and-ids). |
| `KeyReleased has no handler of its own: use Engine::on_event` | Handle the event with `Engine::on_event` in `src/main.rs`. |
| `Fix the syntax errors in main_window.rs, then add ...` | Correct the code, then try again. |
| `... would be the handler of two widgets: rename one` | Rename one of the two widgets. |

```mermaid
flowchart TD
    double[Double-click a widget] --> exists{Does its handler exist?}
    exists -->|yes| caret[Code tab, caret in the body]
    exists -->|no| can{Can it be added?}
    can -->|yes| add[Add it and its use lines, one undo step] --> caret
    can -->|no| why[The status bar says why]
```

To insert a whole small task into a handler, such as showing a message or filling a list, use the **Recipes…** button on the Code tab; see [Handler recipes](./handler-recipes.md).

## The widget context menu

**Right-click a widget** in the Designer. Chassis selects it and opens a menu with its **events** first, then the commands that act on it.

![The widget context menu over the form: EVENTS, then Clicked with a mark and on_ok_button_clicked, the other events with FocusGained highlighted, then Cut, Copy, Delete, Bring to Front, Send to Back, and Toggle Inspector](/img/screenshots/chassis-events-menu.png)

| Part | What it shows |
|---|---|
| **EVENTS** | Every event of the widget's type, the default event (such as `Clicked`) first. |
| A filled dot, and a handler name on the right | The form's handler file has the handler: `● Clicked   on_ok_button_clicked`. |
| No dot | There is no handler yet; choosing the event adds it. |
| **Break on Event** | Stops the debugger in the handler of the event you check. See [Break on an event](./debugging.md#break-on-an-event). |
| **Go to Handler in VS Code** (or your preferred IDE) | Opens the widget's handler in [your IDE](./debugging.md#open-in-your-ide). Greyed out until the widget has a handler; hidden without a preferred IDE. |
| **Cut**, **Copy**, **Delete** | As in the **Edit** menu. |
| **Bring to Front**, **Send to Back** | As in the **Form** menu. |
| **Inspector** | Shows or hides the inspector (**F4**). |

**Choose an event** to open or create its handler, exactly as a double-click does: the Code tab shows it with the caret in its body. A command is greyed out when it does not apply. Events that share a handler, such as `FocusGained` and `FocusLost`, both show the shared handler's name once it exists.

```mermaid
flowchart TD
    right[Right-click a widget] --> select[Chassis selects it]
    select --> menu[Events, then commands]
    menu -->|an event| open[Create or open its handler]
    menu -->|a command| run[Run the command]
```

## The Events tab

The inspector's **Events** tab lists every event of the selected widget, so you see which have code without opening the Code tab.

```text
EVENTS  (dot = has code)
•  Clicked   on_ok_button_clicked
•  FocusGained   on_ok_button_focus_gained
   FocusLost   add...
```

- **A ring at the left of a row with code** turns the event's [breakpoint](./debugging.md#break-on-an-event) on when clicked; a **red dot** means it is on.
- **A dot and the handler's name** mean the form's handler file has that handler. **`add...`** means it does not.
- **Click a row** to open the handler in the Code tab, with the caret in its body. A row that says `add...`, an empty handler, or a handler Chassis wrote for a common action opens the **Action** dialog first: choose a [common action](./common-actions.md), or keep **Write the code myself** and press OK to add the handler, exactly as a double-click does. See [Create or open a handler](#create-or-open-a-handler).
- **A common action shows after the handler's name**, such as `show form Settings, modal`, and a handler changed since shows `edited in code`. See [Common actions](./common-actions.md#written-by-chassis-or-edited-in-code).
- **The tab's label counts the events with code**: `Events (2)` for the list above. With none, it reads `Events`. The count follows the code: adding a handler, undoing it, or deleting it changes the count.
- **`!` marks a handler with errors** from the last build, with their number after its name: `!  Clicked   on_ok_button_clicked   1 error`. See [The error list](./getting-started.md#the-error-list).
- **Events that share a registration method**, such as `FocusGained` and `FocusLost`, share one handler, so both rows show it once it exists.
- **Select one widget** to see its events. With several selected, or a widget that has no name yet, the list is empty: name the widget first (handlers are named after it).

The list is the registry's list of events, the same information the events context menu shows.

```mermaid
flowchart LR
    select[Select a widget] --> list[Events tab: registry events and the file's handlers]
    list --> dot[Dot and handler name, or add...]
    list --> count[Events count on the tab label]
    dot -->|click a row| choose{No code, empty, or a common action?}
    choose -->|yes| dialog[Action dialog] --> code[Code tab, or the action written]
    choose -->|no| open[Open the handler] --> code
```

## The code indicator

A small **filled black triangle** in the **upper right-hand corner** of a widget on the Designer's surface means the widget has at least one event handler in the form's code. It shows at a glance which widgets already have code.

- **It follows the code.** Add a handler (by a double-click, the context menu, or the Events tab) and the triangle appears; undo or delete the handler and it goes. A widget with no handlers has none.
- **It is not part of the widget.** The design surface draws it over the form. It is never saved in the resource file or built into your application, and a form that runs or is previewed does not show it.
- **It is flat**, as everything in Pushrod is: no bevel, gradient, shadow, or rounded corner.
- **It is set in 4 pixels** from the widget's top and right edges, so a selected widget's outline and resize handle never merge with it into a black square.
- **It is small**: 8 pixels on a side. A click on the triangle itself does not select the widget; click anywhere else on it.

```mermaid
flowchart LR
    code[Handlers in the code] --> has{Widget has a handler?}
    has -->|yes| mark[Triangle in its upper right corner]
    has -->|no| none[No triangle]
```

## Generated lines are read-only

Chassis matches a handler to its widget by its name and signature, so it protects the lines it generates. They are shaded, and typing in them, or deleting or pasting over them, does nothing.

| Lines | Shaded and read-only? |
|---|---|
| The comment at the top of the file | Yes |
| The signature of a widget's handler, such as `pub fn on_ok_button_clicked(...) {` | Yes |
| The closing `}` of a widget's handler | Yes |
| The body of a handler | No, write your code here |
| Your own functions, `use` lines, and anything else | No |

A widget's handler is a function named `on_<widget>_<event>` for a widget of the form. One you type yourself is protected from the next save on, or as soon as Chassis adds a handler to the file.

To change a handler's name, rename its widget in the inspector: see [Names and IDs](./inspector.md#names-and-ids).

## Rename or delete a widget that has handlers

Your code never goes away without your say, and what Chassis leaves still builds.

**Rename a widget** in the inspector, and its handlers are renamed with it: `on_ok_button_clicked` becomes `on_save_button_clicked`. The next save wires the new names. See [Names and IDs](./inspector.md#names-and-ids).

**Delete or cut a widget** that has handlers, and Chassis asks first. A container counts the handlers of the widgets inside it too.

![An alert over the Chassis window: Keep the handlers of OkButton? 1 handler. Kept code is listed in Form > Orphaned Handlers. The buttons are Keep, Delete, and Cancel](/img/screenshots/chassis-keep-handlers.png)

| Button | What happens |
|---|---|
| **Keep** (**Return**) | The widget goes. Its handlers stay in the code as **orphaned handlers**: no widget runs them, and all of their lines can be edited. |
| **Delete** | The widget and its handlers go, with the comments and attributes right above each handler. |
| **Cancel** (**Escape**) | Nothing changes. |

Either way it is **one undo step**: **Edit ▸ Undo** in the Designer brings back the widget and its handlers.

A widget that later gets the deleted widget's name takes over its orphaned handlers, since a handler belongs to a widget by its name.

### Orphaned handlers

**Choose Form ▸ Orphaned Handlers…** to list the open form's orphaned handlers: every function named `on_...` that matches no widget and event of the form.

![The Orphaned Handlers dialog: on_ok_button_clicked is selected in the Handlers list, CancelButton Clicked is selected in the Reattach to list, and below are the buttons Reattach, Delete, and Close](/img/screenshots/chassis-orphaned-handlers.png)

1. **Select a handler** on the left. The right-hand list shows the events it can handle: those of the form's widgets that have no handler yet and pass the same [parameters](#parameters).
2. **Select an event** and **click Reattach**. The handler is renamed for that event, and the next save wires it. Its body does not change.
3. Or **click Delete** to delete the handler.

The dialog stays open for the next handler. Each change is one undo step of the Designer.

```mermaid
flowchart TD
    delete[Delete or cut a widget] --> has{Has handlers?}
    has -->|no| gone[The widget goes]
    has -->|yes| ask{Keep the handlers?}
    ask -->|Keep| orphan[Orphaned handlers]
    ask -->|Delete| both[The widget and its handlers go]
    ask -->|Cancel| same[Nothing changes]
    orphan --> list[Form ▸ Orphaned Handlers…]
    list --> reattach[Reattach to another event]
    list --> remove[Delete]
```

### When code is left as it is

| Message | What to do |
|---|---|
| `Kept on_ok_button_clicked: main_window.rs still uses it` | Other code in the file calls the handler, so it was kept. Change that code, then delete the handler in **Form ▸ Orphaned Handlers…**. |
| `Other code in main_window.rs uses on_ok_button_clicked: change that first` | The same, when reattaching or deleting in the dialog. |
| `Kept the handlers: main_window.rs has syntax errors` | Chassis cannot tell where the handlers end. Correct the code, then delete them in the dialog. |
| `Line 9 of main_window.rs still uses OK_BUTTON` | Your code names the deleted widget, whose constant is gone after the next save. Change that line, or the project will not build. |

Chassis looks only in the form's own handler file. If `src/main.rs` or another file uses a handler or a widget you delete, the compiler tells you. `use` lines are yours too: one that only a deleted handler needed stays, and the compiler warns that it is unused.

## The caret selects the widget

Move the caret into a widget's handler, with the mouse or the keys, and Chassis selects that widget. The inspector shows its name, type, and ID, and it is still selected when you go back to the Designer. Outside every handler, the selection stays as it was.

While the Code tab is active, the inspector shows its **Events** tab, which names the handler the caret is in. Back in the Designer, it returns to the tab it had before.

```mermaid
flowchart LR
    caret[Caret moves] --> inside{In a widget's handler?}
    inside -->|yes| select[Select the widget]
    select --> inspector[Inspector: the widget, Events tab]
    inside -->|no| keep[Keep the selection]
```

## The status bar

| Field | Example |
|---|---|
| Resource file | `contacts.prsc` |
| Handler file | `contact_dialog.rs` |
| Caret | `Ln 12, Col 5` |
| Language | `Rust` |
| Hint, or the latest message | `Generated lines are read-only` |

## Code intelligence

When [rust-analyzer](https://rust-analyzer.github.io/) is installed, Chassis runs it for the open project and the Code tab understands your code:

| You | You see |
|---|---|
| Press **Ctrl+Space**, or type `.` or `::` | A completion list below the word you are typing, filtered as you type. **Up** and **Down** choose, **Return** or **Tab** (or a click) puts the choice in place, **Escape** closes it. |
| Rest the pointer on a name | What rust-analyzer says about it, such as its type and documentation, in a popup above the line. An error or warning there comes first. |
| Type `(` or `,` in a call | The signature of the function you are calling, until you type `)`. |
| Type | Errors underlined in red and warnings in amber, each with a marker of the same color in the gutter, as rust-analyzer finds them. |

The popups and underlines are flat, in Pushrod's style: a white panel with a black border, the chosen completion inverted, and straight lines under errors.

rust-analyzer is optional. Chassis looks for the `rust-analyzer` program on your `PATH` when you open a project. Install it with `rustup component add rust-analyzer`. Without it, the status bar says `rust-analyzer not found: completion and inline errors are off` once, and everything else in the Code tab works as before. If rust-analyzer stops, the status bar says so, and Chassis does not start it again until you open another project. A completion that would change a generated line is refused, like typing there.

rust-analyzer sees your unsaved code as you type: Chassis sends it the handler file's text after every edit, and the file on disk only changes when you save.

```mermaid
sequenceDiagram
    participant You
    participant Code as Code tab
    participant RA as rust-analyzer
    You->>Code: type "state."
    Code->>RA: the new text, then a completion request
    RA-->>Code: completions
    Code-->>You: the completion list
    RA-->>Code: errors and warnings
    Code-->>You: underlines and gutter markers
```

## Editor themes

**View ▸ Editor Theme** chooses the colors of the Code tab's editor. Choosing a theme recolors the open Code tab at once: the file stays open, with its text, selection, and scroll position.

| Theme | Colors |
|---|---|
| **Light** | Today's colors, from the mockups: black text on white, a light gray gutter, the selection inverted. The default. |
| **Dark** | Light gray text on near black, the selection inverted. |
| **High contrast** | White text on black, bright syntax colors, a yellow selection. |
| **Dark+**, **Light+**, **Monokai**, **Solarized Dark**, **Solarized Light** | The colors of VS Code's themes of those names. |
| **Darcula**, **IntelliJ Light** | The colors of IntelliJ IDEA's color schemes of those names. |

A theme covers the syntax colors (keywords, strings, numbers, comments, function names, and types) and the editor's own colors: the background and text, the gutter and its line numbers, the current line, the selection, the caret, the outline of find matches, the box around matching brackets, and the shading of generated lines. Only the editor is themed: the rest of Chassis, the find bar's field and buttons, and the completion and hover popups keep Pushrod's look.

Every theme is drawn flat, in Pushrod's style: plain colors and one-pixel outlines, with no gradients, shadows, or rounded corners. Where a VS Code theme uses a see-through color, it is blended over the background.

**Contrast.** Dark and High contrast meet [WCAG 2](https://www.w3.org/TR/WCAG21/#contrast-minimum) level AA: at least 4.5:1 for text, line numbers, and selected text, and 3:1 for the outline of a find match. The VS Code and IntelliJ themes keep their own colors, even where they fall short. A theme that falls short is listed in the menu with **(low contrast)** after its name:

| Theme | Falls short in |
|---|---|
| Light | Line numbers (the mockup's gray, 2.5:1) |
| Solarized Dark | Line numbers, selection |
| Solarized Light | Text, line numbers, selection |
| Darcula | Line numbers, find matches |
| IntelliJ Light | Line numbers, find matches |

**Where it is kept.** The choice is saved at once in `settings.json`, in your configuration folder (see [Workspace settings](./overview.md#workspace-settings)), never in the project, and comes back when Chassis starts. A theme that does not exist (from a newer version of Chassis, say) draws Light.

```mermaid
flowchart LR
    choose[View ▸ Editor Theme] --> recolor[Code tab redrawn in the theme]
    choose --> save[settings.json, in the configuration folder]
    start[Chassis starts] --> load[Read settings.json] --> recolor
```

**Credits.** Dark+, Light+, Monokai, Solarized Dark, and Solarized Light take their colors from Visual Studio Code (MIT); Darcula and IntelliJ Light from IntelliJ IDEA Community Edition (Apache-2.0). Only the colors are taken, and the names describe the color schemes; the source files and licenses are listed in `chassis-code-editor/THIRD_PARTY_NOTICES.md`.

## Undo and the clipboard

While the Code tab is active, **Undo** and **Redo** work on the code, from the keys, the **Edit** menu, and the toolbar. Cut, Copy, Paste, Delete, and Select All work on the code with their usual keys; their **Edit** menu items act on widgets, so they are dimmed. Opening another form, or renaming a widget that has handlers, starts a new undo history for the code.

## Changes made in another editor

When the open form's handler file changes on disk, for example because you edited it in another editor or an [AI assistant](./assistant.md) such as Claude Code wrote it, the Code tab reads it again within a second and the status bar says `main_window.rs changed on disk and was reloaded`. Code you have edited and not saved is never replaced: Save then refuses to overwrite the file, as below.

## Saving

**File ▸ Save** (**Ctrl+S**) writes every handler file you edited, along with the rest of the project. Unsaved code is kept while you work on other forms, and when you rename the form.

Save writes nothing at all, and says why, when:

- **The code has a syntax error.** Chassis reads the handlers back from the file, so the code must be complete: every `{` needs its `}`.
- **The file was changed outside Chassis** since it was opened, for example in another editor. Chassis does not overwrite that change.

A form without a handler file shows the starting comment. The file is created, and added to `src/forms/mod.rs`, when you save your first edit.

```mermaid
flowchart LR
    save[Save] --> disk{File unchanged on disk?}
    disk -->|no| stop[Nothing is written]
    disk -->|yes| parses{No syntax errors?}
    parses -->|no| stop
    parses -->|yes| write[Write the handler files, then the project]
```

## For developers

Creating and opening handlers lives in `chassis::code::handlers`:

| Item | Does |
|---|---|
| `open` | Opens the handler of a widget's event, adding it first if needed. Returns `Opened::Existing` or `Opened::Created`, or `None` when the status bar says why not. |
| `open_default` | The same for the widget's default event, as a double-click does. |
| `stub` | Writes a handler with an empty body, and says which types it needs imported. |
| `callback_params` | The parameters an engine registration method passes a handler. |

The Designer's double-click is Pushrod's `DesignActivated` engine event; see [Design-mode hooks for Chassis](../forms/design-mode-hooks-for-chassis.md#engine-events).

Keeping handlers in step with the form lives in `chassis::code::sync`, and the dialog in `chassis::code::orphans`:

| Item | Does |
|---|---|
| `DeletedWidgets` | What deleting widgets does to the form's code; part of the designer's `FormEdit`. |
| `orphans` | Lists a form's handlers that no widget has. |
| `targets` | Lists the events an orphaned handler can be reattached to. |
| `HandlerEdit` | The undoable reattaching or deleting of one handler. |
| `remove_functions` | Removes functions from Rust source with their comments and attributes. |

The Code tab lives in `chassis::code::view`:

| Item | Does |
|---|---|
| `load` | Shows the open form's handler file in the editor and guards its generated lines. |
| `guarded_lines` | Works out which lines are generated. |
| `function_at`, `function_at_caret` | Find the function a line, or the caret, is in, and the widget it belongs to. |
| `status_fields` | The status bar's fields. |
| `edits`, `saved` | The edited files for Save, and what happens after it. |
| `set_editor_theme` | Draws the Code tab in a theme, marks it in **View ▸ Editor Theme**, and saves it in the settings. |
| `apply_editor_theme` | Draws the Code tab in the theme the settings name; `restore_session` runs it at start. |

**View ▸ Editor Theme** lives in `chassis::code::theme_menu`: `item` builds the submenu, `label` adds **(low contrast)** to a theme below AA, `theme_of` and `theme_at` find a theme by its saved id or its entry, and `show` marks the theme drawn. The settings keep the theme's id as `editor_theme` (`Settings::editor_theme`).

The themes themselves are in the code editor crate: `chassis_code_editor::EditorTheme` holds every color, `CodeEditor::set_editor_theme` applies one, `EditorTheme::contrast_shortfalls` checks it against AA, and `chassis_code_editor::themes` has the built-in ones (`themes::BUILT_IN`, `themes::find`).

Code intelligence lives in `chassis::code::lsp`, the Language Server Protocol client, and `chassis::code::intelligence`, which connects it to the editor:

| Item | Does |
|---|---|
| `LanguageServer` | Starts a language server (`start`), sends documents (`open`, `change`, `close`), asks for completions, hover text, and signatures (`request`), and stops it (`shutdown`). A reader thread posts each answer to the window as an `LspEvent`. |
| `RUST_ANALYZER` | The program Chassis runs, found through `PATH`. |
| `lsp_position`, `byte_offset` | Convert between the editor's byte offsets and the protocol's lines and UTF-16 columns. |
| `completion_items`, `hover_text`, `signature_text`, `diagnostics_of` | Read the server's answers. |
| `CodeIntelligence` | The state's link to the server: `program` (`None` turns code intelligence off; the `chassis` command sets `RUST_ANALYZER`), `is_running`, `unavailable`, `diagnostics`. |
| `sync`, `handle` | Keep the server in step with the Code tab, and show its answers in the editor. |

`chassis::project::io::save_project_with_code` writes the project with its edited handler files. It checks every file before it writes the first one. The guards are the code editor's `add_guarded_lines`; see [Code editor API](./code-editor-api.md).
