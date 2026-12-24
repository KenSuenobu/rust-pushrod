---
sidebar_position: 7.4
title: Common actions
description: Choose what an event does in Chassis's Events tab (show a form, close this form, show a message, set a property, run an action, or open a URL) and Chassis writes the handler as short, commented Rust that is yours once you change it.
---

# Common actions

A button that opens a second form shouldn't need closures and ownership first. In the inspector's **Events** tab, an event can take a **common action**, chosen from a list. Chassis writes the event's handler for you, as short, commented Rust in the form's own handler file, and connects the event to it. **Show Code** takes you to that Rust, so each action also shows how to write it yourself.

The form file stores nothing about the action. The action is only in the Rust ([decision 1](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/decisions/0001-the-form-describes-rust-decides.md)).

## Choose an action

1. **Select** a named widget on the Designer, and open the inspector's **Events** tab.
2. **Click** the row of an event with no code, such as `Clicked   add...`. The **Action** dialog opens.
3. **Choose** an action, and what it needs:

| Action | Asks for | What the handler does |
|---|---|---|
| Write the code myself | nothing | Adds an empty handler and opens it in the Code tab, as before |
| Show a form | the form, and **modal** or **not modal** | Opens the form in a window of its own. A modal one is a dialog of this window, which takes no input until it closes |
| Close this form | **accepted** or **canceled** | Closes this form's window, and reports how it was closed |
| Show a message | the message | Shows it over the window, with an OK button |
| Set a property | the widget, the property, and a value or another widget's property | Gives the property the value when the event happens |
| Run an action | an action from the action list | Runs it, as its menu item, shortcut, or button would |
| Open a URL | the URL | Opens it in the system browser |

4. **Click OK** (or press Return). Chassis writes the handler and stays on the Designer. **Show Code** writes it too, then shows it in the Code tab. Either is one undo step.

The action list holds the action names your menus, your widgets' `action` property, and your resource file's action symbols use.

![The Events tab, the Action dialog choosing Show a form and Set a property, the Rust it writes, and the tab showing an action and an edited handler](/img/screenshots/chassis-common-actions.png)

## What Chassis writes

Choosing **Show a form**, **Settings**, **modal** for the `Clicked` event of `OpenButton` writes:

```rust
pub fn on_open_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: show form Settings, modal
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::{common_actions, ids};

    // Open the Settings form in a window of its own.  `true` makes it modal: this window
    // takes no input until that one closes.
    common_actions::show_form(ui, ids::forms::SETTINGS, true);
}
```

And **Close this form**, **accepted**, for the `Clicked` event of the Settings form's `OkButton`:

```rust
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // Chassis action: close this form, accepted
    // Chassis wrote this from the Events tab.  Change it, and it is yours: Chassis leaves it alone.
    use crate::generated::common_actions::{self, Outcome};

    // Close this form, and report that it was accepted.  The program reads the report
    // with `common_actions::outcome` and decides what it means.
    common_actions::close_form(ui, Outcome::Accepted);
}
```

With those two, a button opens a second form and another closes it, and no code was typed.

- **The first line says which action it is.** Chassis reads it back, so the Events tab shows the action again when the project is opened later.
- **Closing reports how.** The program reads it with `common_actions::outcome(ids::forms::SETTINGS)`, which returns `Some(Outcome::Accepted)` or `Some(Outcome::Canceled)`, and decides what that means.
- **The other actions are plain Pushrod.** Show a message calls `ui.alert(...)`, Run an action calls `ui.actions().find_by_name("save")` and `ui.trigger_action(...)`, and Open a URL calls `ui.open_url(...)`.

### The generated `common_actions` module

Some actions need more than one line of Rust: opening a form in a window of its own, closing it with a report, and finding a widget of the handler's own form. When any form's code calls them, Save also writes `src/generated/common_actions.rs`. Like every file under `src/generated/`, it is rewritten in full. It holds:

| Item | Does |
|---|---|
| `show_form(ui, form, modal)` | Opens any form of the project in a window of its own, with its handlers wired. |
| `close_form(ui, outcome)` | Closes the handler's window and records `Outcome::Accepted` or `Outcome::Canceled`. Closing the last window ends the program. |
| `outcome(form)` | How a form was last closed. |
| `widget(ui, index)` | Finds a widget of the form the handler's window shows. |
| `property(ui, index, name)`, `set_property(ui, index, name, value)` | Read and set a property of such a widget. |
| `window(form)` | Builds a form's engine and window options, to open it yourself. |

Each form's wiring then starts with `super::common_actions::remember(engine, form);`, so a handler can find its form's widgets.

## Written by Chassis, or edited in code

A handler is Chassis's while its body reads exactly as Chassis writes it. Spacing and line breaks don't count, so `cargo fmt` changes nothing. Once you change anything else, the handler is **yours**:

```text
EVENTS  (dot = has code)
•  Clicked      on_open_button_clicked       show form Settings, modal
•  KeyPressed   on_open_button_key_pressed   edited in code
   FocusLost    add...
```

- **A handler Chassis wrote** shows its action after its name. Clicking the row opens the Action dialog with that action chosen. Choosing another action replaces the handler's body.
- **A handler you changed** shows **edited in code**. Clicking the row opens it in the Code tab. Chassis never overwrites it.
- **An empty handler** can take an action too. A handler with code you wrote opens in the Code tab, as before.
- **Renaming a widget** renames it in the actions Chassis wrote, and renaming a form changes the ID module they name. A handler you changed keeps the old name, so the build stops on it.

```mermaid
flowchart LR
    row[Click an Events tab row] --> can{No code, empty, or Chassis's?}
    can -->|yes| dialog[Action dialog]
    can -->|no| code[Code tab]
    dialog -->|OK| write[Handler written, one undo step]
    dialog -->|Show Code| write2[Handler written] --> code
    write --> tab[Events tab shows the action]
    tab -->|you change the body| edited[edited in code: never overwritten]
```

## For developers

Common actions live in `chassis::inspector::behaviors`, and the dialog in `chassis::inspector::action_dialog`:

| Item | Does |
|---|---|
| `CommonAction` | One action. `spec` describes it as the handler's first line does, `from_spec` reads that back, and `body` writes the handler's Rust. |
| `read` | Tells what a handler holds: `HandlerCode::Empty`, `Written(action)`, `Edited`, or `Code`. |
| `set` | Writes an action into a form's code. It adds the handler, or replaces the body of an empty or unchanged one, and refuses an edited one. |
| `rename_widget`, `rename_module` | Keep the actions Chassis wrote in step with a renamed widget or form. |
| `uses_common_actions`, `common_actions_source` | Decide whether to generate `src/generated/common_actions.rs`, and write it. |
| `action_names` | The action list the dialog offers. |
| `action_dialog::open`, `ActionEdit` | Open the dialog, and write an action as one undo step. |

`chassis/tests/common_actions.rs` builds a project with one handler per action and compiles the generated code it commits under `chassis/tests/acted/`. It then clicks the main form's button to open the Settings form as a dialog window, and clicks OK to close it. `CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test common_actions` rewrites the committed files.

The mockup is `docs/mockups/22.4-1.png`.
