---
sidebar_position: 9.9756
title: Shortcuts Editor
description: "A filterable table of actions and their keyboard shortcuts, with a shortcut field, conflict detection and Reassign, Reset, and Reset All."
---

# Shortcuts Editor

`ShortcutsEditor` (module `pushrod_extra_widgets::shortcuts_editor`, registered as `extra.shortcuts_editor`) lets the user **change the keyboard shortcuts** of the application's actions. It shows a table of the actions with their **Category**, **Action**, and **Shortcut**, a [filter field](filter-field.md) over it that matches action names or key combinations, and a [shortcut field](shortcut-field.md) that records a new combination for the selected action. A combination another action uses is named (`Used by Save As…`) and **Reassign** takes it over. **Reset** and **Reset All** put back the defaults.

![A shortcuts editor: "save" typed in the filter, the table showing Save, Save As..., and Save All with Save All selected, the shortcut field showing Ctrl+Shift+S with "Used by Save As..." under it, and the Reassign, Reset, and Reset All buttons](/img/screenshots/shortcuts-editor.png)

```mermaid
flowchart LR
  A[Actions] -- ShortcutsEditor::new --> E[ShortcutsEditor]
  F[filter] --> T[table]
  T -- selected action --> S[shortcut field]
  S -- combination, or Used by --> E
  R[Reassign / Reset / Reset All] --> E
  E -- ShortcutsChanged --> C[on_shortcuts_change]
  C -- set_action_shortcut --> A
```

## Adding one

Make the editor from the engine's actions, give each action a category, and register `on_shortcuts_change`: the actions already have the new shortcuts when it runs, so it only has to save them.

```rust checked title="src/shortcuts.rs"
use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod_extra_widgets::shortcuts_editor::{ShortcutsEditor, ShortcutsEditorCallbacks};

/// What the application keeps about its shortcuts.
#[derive(Debug, Default)]
pub struct App {
    /// Every action's shortcut, as last changed by the user, to save.
    pub saved: Vec<(ActionId, Option<Shortcut>)>,
}

/// Builds a window with three actions and an editor of their shortcuts.
///
/// # Returns
///
/// The engine.
pub fn settings() -> Engine<App> {
    let mut engine: Engine<App> = Engine::new(size(460, 260), 30);
    let ctrl = Modifiers::CTRL;
    let save = engine.add_action(Action::new("Save").shortcut(Shortcut::new(Key::Char('s'), ctrl)));
    let save_as = engine.add_action(
        Action::new("Save As…").shortcut(Shortcut::new(Key::Char('s'), ctrl | Modifiers::SHIFT)),
    );
    let save_all = engine.add_action(Action::new("Save All"));
    let editor = engine.add_widget(
        ShortcutsEditor::new(engine.actions())
            .category(save, "File")
            .category(save_as, "File")
            .category(save_all, "File")
            .at(10, 10),
    );

    engine.on_shortcuts_change(editor, move |app, ui, _changed| {
        if let Some(editor) = ui.widgets().get_as::<ShortcutsEditor>(editor) {
            app.saved = editor.shortcuts();
        }
    });

    engine
}
```

| Method | What it does |
|---|---|
| `ShortcutsEditor::new(&actions)` | The editor, 434 by 230 pixels, with one row per action. The shortcuts the actions have now are the defaults. |
| `category(action, name)` | The text in the Category column for an action, such as `File`. |
| `default_shortcut(action, shortcut)` | What Reset puts back for an action, in place of the shortcut it had. Use it when the actions already carry the user's saved shortcuts. |
| `at(x, y)`, `size(width, height)` | Where it goes and how big it is; the table takes the room the other parts leave. |
| `set_actions(&actions)` | Lists the actions again, for an editor loaded from a form file. |
| `shortcuts()` | Every action's shortcut as the editor has it, in the order of the actions: what to save. |
| `ShortcutsEditor::apply(ui, id)` | Gives the actions the editor's shortcuts from a callback; `on_shortcuts_change` does it for you. |

`Engine::set_action_shortcut` and `Ui::set_action_shortcut` change one action's shortcut from code; the editor uses them.

## Using it

| Input | What happens |
|---|---|
| Type in the filter | The table keeps the rows whose action or shortcut contains the text, ignoring case: `save` or `ctrl+shift`. |
| Click a row, or move to it with the arrow keys | `Shortcut for Save All:` and the shortcut field show the action and its combination. |
| Return or a double click on a row | Moves the focus to the shortcut field, which starts recording. |
| Record a combination nobody uses | The action takes it. |
| Record a combination another action uses | The field shows it with `Used by` and that action, and **Reassign** is enabled. |
| **Reassign** | The selected action takes the combination; the other action is left without one. |
| Backspace in the shortcut field | The action is left without a shortcut. |
| **Reset** | Puts back the selected action's default. If another action has that combination by now, it is left without one. |
| **Reset All** | Puts back every default. |

**Reassign** is enabled only while there is a conflict to settle, **Reset** only while the selected action's shortcut is not its default, and **Reset All** only while any shortcut is not. Labels are shown without their mnemonic marker (`_Save` reads `Save`).

The parts are ordinary widgets named `filter`, `table`, `shortcut_label`, `shortcut`, `reassign`, `reset`, and `reset_all`; get one with `ui.widgets().part(editor, "table")`.

## In a form file

`extra.shortcuts_editor` takes only the core properties. It starts with no actions; give it them with `set_actions(ui.actions())`.

## Events and callbacks

| Event | When | Callback |
|---|---|---|
| `ShortcutsChanged { id }` | The user recorded, cleared, reassigned, or reset a shortcut | `on_shortcuts_change(id, ..)` |

Changes made from code emit nothing. Each action whose shortcut changes emits the engine event `ActionChanged`, and the parts emit their own events (`SelectionChanged`, `ValueChanged`, `Clicked`).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Shortcuts Editor**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KShortcutsEditor, the Qt Creator and GTK keyboard shortcut settings, macOS keyboard shortcut preferences. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
