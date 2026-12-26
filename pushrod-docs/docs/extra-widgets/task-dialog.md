---
sidebar_position: 9.97
title: Task dialog
description: "An alert with a main instruction, a message, copyable details, a \"don't ask again\" box, and command choices with descriptions."
---

# Task dialog

`TaskDialog` (module `pushrod_extra_widgets::task_dialog`, registered as `extra.task_dialog`) is an **alert with room for more**: a main instruction in larger text, a message, details that unfold and can be copied, a "don't ask again" box, and choices that each take a sentence. For a message and a few buttons, the [alert](../widgets/alert.md) is enough.

![Two task dialogs: "Save changes to notes.md?" with the commands Save (highlighted) and Don't save, a "Don't ask again" box, and Cancel; and "The file couldn't be opened." with its details open, a Copy button, and OK](/img/screenshots/task-dialog.png)

```mermaid
flowchart LR
  O[open] --> D[Modal dialog]
  D -->|Details| E[Details and Copy show]
  E --> D
  D -->|A command or a button| C[completion: choice and check state]
```

## Asking

```rust checked title="src/close.rs"
use pushrod::engine::Ui;
use pushrod_extra_widgets::task_dialog::{TaskChoice, TaskDialog};
use pushrod_widgets::alert::AlertKind;

/// What the application remembers about closing a file.
#[derive(Debug, Default)]
pub struct Closing {
    /// Save without asking from now on.
    pub always_save: bool,
}

/// Asks whether to save before closing.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
pub fn ask_to_save(ui: &mut Ui<Closing>) {
    TaskDialog::new("Save changes to \"notes.md\"?")
        .title("Sample App")
        .icon(AlertKind::Warning)
        .message("Your changes will be lost if you don't save them.")
        .command("Save", "Write the changes to the file")
        .command("Don't save", "Close and discard the changes")
        .check("Don't ask again")
        .button("Cancel")
        .open(ui, |closing, _ui, choice, checked| {
            if choice == TaskChoice::Command(0) {
                closing.always_save = checked;
                // Save the file here.
            }
        });
}
```

| Method of `TaskDialog` | What it adds |
|---|---|
| `new(instruction)` | The first line, in larger text. |
| `title(text)` | The text of the title bar. |
| `icon(AlertKind)` | The kind's symbol in a circle, beside the instruction. None unless asked for. |
| `message(text)` | Text under the instruction. |
| `details(text)` | A "Details" expander, closed at first, over a read-only text area and a **Copy** button that puts all the details on the clipboard. |
| `check(label)` | A check box, unchecked at first. |
| `command(title, description)` | A large choice. Call it once for each. |
| `button(label)` | A button at the lower right. Call it once for each. |
| `default_choice(choice)` | The choice Return makes, if the first one is not the safe one. |

- **The choice** is `TaskChoice::Command(n)` or `TaskChoice::Button(n)`, counted from zero in the order added.
- **Return** chooses the focused command or button, else the default: the first command, or the first button if there are none. The default is drawn inverted (a command) or with a ring (a button), and `open` starts the focus on it.
- **Escape** chooses the last button, so put Cancel last. A dialog with commands and no buttons has no Escape.
- **No commands and no buttons:** the dialog gets one **OK** button.
- **Long text** wraps by an estimate of its length; add a line break if a line of very wide characters is cut off.

The parts are ordinary widgets named `title`, `icon`, `instruction`, `message`, `expander`, `details`, `copy`, `command:0`, `check`, and `button:0` (commands and buttons are numbered); get one with `ui.widgets().part(dialog, "check")`. A dialog has only the parts its contents call for.

## In a form file

`extra.task_dialog` takes `title`, `instruction`, `icon` (`info`, `warning`, `error`, or `question`), `message`, `details`, `check` (the check box's label), `commands` (one per line: the title, a tab, and the description), and `buttons` (one label per line). The application opens it with `Ui::open_modal`, and in the closure reads the answer with `TaskDialog::choice(dismissed_by)` and `TaskDialog::is_checked(cache)`.

`Ui::open_modal` puts the focus on the dialog's first Tab stop, not on the default choice. After opening, focus the default's part (such as `command:0`) with `set_focus`, or Return acts on whatever has the focus.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| (completion) | A command or a button is chosen | The closure given to `open` receives the choice and the check state |

The parts emit their usual events (`Clicked`, `Toggled`), and opening and closing emit the engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Task Dialog**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Windows task dialogs and command links, Qt QMessageBox detailed text and check box, macOS NSAlert suppression and accessory views, GEM form_alert. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
