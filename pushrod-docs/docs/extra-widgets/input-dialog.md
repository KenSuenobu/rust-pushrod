---
sidebar_position: 9.95
title: Input dialog
description: "A one-call modal dialog that asks for one value: a text, a number, or a choice from a list."
---

# Input dialog

`InputDialog` (module `pushrod_extra_widgets::input_dialog`, registered as `extra.input_dialog`) is a **one-call modal dialog that asks for one value**: a name for a new folder, a number of copies, one item from a list.

![Three dialogs: "New Folder" with an empty name field and OK disabled; the same with "Invoices" typed and OK enabled; and "Print" with a Copies spin box showing 2](/img/screenshots/input-dialog.png)

| Constructor | Field | Value |
|---|---|---|
| `InputDialog::text(label, default)` | A [text field](../widgets/text-field.md) | `String` |
| `InputDialog::number(label, value, min, max)` | A [spin box](../widgets/spin-box.md) beside the message | `f64` |
| `InputDialog::choice(label, items, true)` | A [combo box](../widgets/combo-box.md): pick an item or type another value | `String` |
| `InputDialog::choice(label, items, false)` | A [choice button](../widgets/choice-button.md): the items only | `String` |

- **OK** is the default button: **Return** chooses it. **Escape** chooses **Cancel**.
- **Validation:** while the `validate` closure rejects the value, OK is disabled and Return does nothing.
- **Closing** removes the dialog from the window and runs the completion closure with `Some(value)` for OK, or `None` for Cancel.

```mermaid
flowchart LR
  O[open] --> E[User edits the value] --> V{validate accepts it?}
  V -->|No| D[OK disabled] --> E
  V -->|Yes| K[OK or Return] --> S["completion(Some(value))"]
  E --> C[Cancel or Escape] --> N["completion(None)"]
```

## Asking for a value

```rust checked title="src/folders.rs"
use pushrod::engine::Ui;
use pushrod_extra_widgets::input_dialog::InputDialog;

/// The folders made so far.
#[derive(Debug, Default)]
pub struct Folders {
    /// Their names.
    pub names: Vec<String>,
}

/// Asks for a name and adds a folder with it.  Call it from any callback.
///
/// # Arguments
///
/// * `ui` - The callback's handle.
pub fn new_folder(ui: &mut Ui<Folders>) {
    InputDialog::text("Name for the new folder:", "")
        .title("New Folder")
        .validate(|name: &String| !name.trim().is_empty())
        .open(ui, |folders: &mut Folders, _ui, name| {
            if let Some(name) = name {
                folders.names.push(name);
            }
        });
}
```

| Method | What it does |
|---|---|
| `.title(text)` | The title bar's text. It is empty by default. |
| `.validate(check)` | OK is enabled only while `check(&value)` returns `true`. |
| `.open(ui, completion)` | Adds the dialog to the window, centers it, opens it, and returns its ID. |
| `.value(cache)` | For a dialog you opened yourself (from a form file): the value now, or `None` if there is none or it is rejected. |

The parts are ordinary widgets named `title`, `message`, `field`, `cancel`, and `ok`. After `open`, get one with `ui.widgets().part(dialog, "field")`, for example to give a number's spin box decimals with `set_decimals`.

## In a form file

`extra.input_dialog` takes the common properties and:

| Property | Kind | Default |
|---|---|---|
| `kind` | text: `text`, `number`, or `choice` | `text` |
| `title`, `label` | text | empty |
| `value` | text, what a `text` dialog starts with | empty |
| `number`, `min`, `max` | float, for `number` | `min`, 0, 100 |
| `items` | text, one item per line, for `choice` | none |
| `editable` | bool, for `choice` | `false` |

A dialog from a form is opened like any other modal dialog, with `Ui::open_modal`; read its value with `value(cache)` in the callback, where `cache` is `ui.widgets()`. It stays where the form puts it, and is not removed when it closes. A form can't give it a `validate` closure.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| (completion) | OK or Cancel | The closure given to `open`: `FnOnce(&mut S, &mut Ui<S>, Option<T>)` |

It emits no events of its own. Opening and closing it emit the usual engine events (`ModalOpened`, `DialogDismissRequested`, `ModalClosed`).

## Notes

- **Numbers:** OK takes what the field shows, kept inside the range, including a number typed just before Return. The spin box takes up a typed number when you press Return or leave the field, so that is when `validate` enables or disables OK for it.
- **A window with its own layout:** the dialog is added to the window's root and places itself. A layout on the root must leave it alone, as for an [alert](../widgets/alert.md).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Input Dialog**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QInputDialog, Motif prompt and selection dialogs (XmSelectionBox), KDE input dialogs, Delphi InputBox, Java JOptionPane. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
