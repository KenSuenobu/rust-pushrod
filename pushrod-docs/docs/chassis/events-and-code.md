---
sidebar_position: 7
title: Events and code
description: The Chassis Code tab, which edits a form's event handlers, keeps the generated lines read-only, and selects the widget whose handler the caret is in.
---

# Events and code

A form's event handlers live in its **handler file**, `src/forms/<form>.rs`: `ContactDialog` is `src/forms/contact_dialog.rs`. The **Code** tab edits that file inside Chassis. **Press F12** or **click Code** to open it.

![The Code tab with contact_dialog.rs: the header comment and the first and last line of each handler are shaded, the caret is on line 9 in on_ok_button_focus_gained, the inspector shows OkButton with its Events tab, and the status bar reads contacts.prsc, contact_dialog.rs, Ln 9, Col 5, Rust, Generated lines are read-only](/img/screenshots/chassis-code-tab.png)

The code is highlighted as Rust, with line numbers. Editing works as in any code editor; see [The code editor](./code-editor.md) for its keys, find and replace, and indenting.

## Generated lines are read-only

Chassis matches a handler to its widget by its name and signature, so it protects the lines it generates. They are shaded, and typing in them, or deleting or pasting over them, does nothing.

| Lines | Shaded and read-only? |
|---|---|
| The comment at the top of the file | Yes |
| The signature of a widget's handler, such as `pub fn on_ok_button_clicked(...) {` | Yes |
| The closing `}` of a widget's handler | Yes |
| The body of a handler | No, write your code here |
| Your own functions, `use` lines, and anything else | No |

A widget's handler is a function named `on_<widget>_<event>` for a widget of the form. One you type yourself is protected from the next save on.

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
| Caret | `Ln 9, Col 5` |
| Language | `Rust` |
| Hint, or the latest message | `Generated lines are read-only` |

## Undo and the clipboard

While the Code tab is active, **Undo** and **Redo** work on the code, from the keys, the **Edit** menu, and the toolbar. Cut, Copy, Paste, Delete, and Select All work on the code with their usual keys; their **Edit** menu items act on widgets, so they are dimmed. Opening another form starts a new undo history for the code.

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

The Code tab lives in `chassis::code::view`:

| Item | Does |
|---|---|
| `load` | Shows the open form's handler file in the editor and guards its generated lines. |
| `guarded_lines` | Works out which lines are generated. |
| `function_at`, `function_at_caret` | Find the function a line, or the caret, is in, and the widget it belongs to. |
| `status_fields` | The status bar's fields. |
| `edits`, `saved` | The edited files for Save, and what happens after it. |

`chassis::project::io::save_project_with_code` writes the project with its edited handler files. It checks every file before it writes the first one. The guards are the code editor's `add_guarded_lines`; see [Code editor API](./code-editor-api.md).
