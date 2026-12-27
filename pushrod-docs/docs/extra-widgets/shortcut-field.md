---
sidebar_position: 4.77
title: Shortcut field
description: "A field that records a key combination, and rejects one already in use."
---

# Shortcut field

Letting users change keyboard shortcuts needs a field that captures a key combination instead of typing text, and warns when the combination is taken. `ShortcutField` (module `pushrod_extra_widgets::shortcut_field`, registered as `extra.shortcut_field`) is that field. Its value is a `Shortcut`, the type [actions](../events/actions-and-keyboard-shortcuts.md) use.

![Five states of a field labelled Save: holding Ctrl+S; recording with "Press keys…"; showing "Ctrl+Shift+…" while the modifiers are held; holding Ctrl+Shift+S; and refusing Ctrl+O with "Used by Open" underneath](/img/screenshots/shortcut-field.png)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Recording: click or focus
    Recording --> Recording: combination in use
    Recording --> Idle: free combination, or Backspace
    Recording --> Idle: Escape, or focus leaves
```

## Creating one

```rust checked title="src/preferences.rs"
use pushrod::action::{Shortcut, StandardShortcut};
use pushrod::engine::Engine;
use pushrod_extra_widgets::shortcut_field::{ShortcutField, ShortcutFieldCallbacks};

/// Adds a field for the Save shortcut, which refuses the one Open uses.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the Save shortcut.
pub fn build(engine: &mut Engine<Option<Shortcut>>) {
    let open = StandardShortcut::Open.shortcut();
    let save = engine.add_widget(
        ShortcutField::new()
            .value(Some(StandardShortcut::Save.shortcut()))
            .conflicts(move |combo| (*combo == open).then(|| "Open".to_string()))
            .at(80, 20),
    );

    engine.on_shortcut_change(save, |shortcut, _ui, _id, combo| *shortcut = combo);
}
```

| Method | What it does |
|---|---|
| `ShortcutField::new()` | An empty field, 164 by 48 pixels: the box, the ring shown while recording, and the line under it. |
| `.value(v)`, `set_value(..)`, `get_value()` | The combination, an `Option<Shortcut>`. Setting it asks no conflicts closure and emits no event. |
| `.conflicts(f)`, `set_conflicts(f)` | Names what already uses a combination (`Some("Open".to_string())`), or returns `None` if it is free. It isn't asked about the field's own value. |
| `.at(x, y)`, `.size(w, h)` | Position and size. Under 48 pixels high there is no room for the conflict line. |

## Recording

Clicking the field, or focusing it, starts recording: it shows "Press keys…", then the modifiers held, such as "Ctrl+Shift+…". The next key that isn't a modifier completes the combination. A combination in use is shown with "Used by …" underneath; the field keeps its value and goes on recording.

While the field records, pressing an action's shortcut records it and doesn't run the action. A shortcut the operating system takes for itself never reaches the application, so it can't be recorded.

| Key | While recording | Focused, not recording |
|---|---|---|
| Escape | cancels, keeping the value | closes a dialog, as usual |
| Backspace | clears the value | clears the value |
| Tab, Shift+Tab | moves the focus | moves the focus |
| Return, Space | recorded | starts recording |
| any other key | recorded | does what it usually does |

With Ctrl, Alt, or Cmd held, Tab is recorded too, and with any modifier so are Escape and Backspace. Keys Pushrod has no name for (`Key::Other`) aren't recorded.

In a form file, `extra.shortcut_field` takes the common properties and `value`, text such as `Ctrl+Shift+S` (empty for none). The application sets what conflicts with `set_conflicts`. Colors set with `set_style` change the box (`background`), the text (`foreground`), and the outlines (`border_color`).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ShortcutChanged { id, combo }` (a custom event) | The user records or clears a combination | `on_shortcut_change(id, \|state, ui, id, combo\| ..)`, from `ShortcutFieldCallbacks` |
| `ValueChanged { id }` | At the same time | `on_value_change(id, ..)` |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Shortcut Field**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QKeySequenceEdit, KDE KKeySequenceWidget, Win32 hotkey control, Delphi THotKey. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
