---
sidebar_position: 15
title: Focus
description: Which widget receives key presses, and when its focus outline shows (keyboard only, always, or never).
---

# Focus

One widget at a time has **keyboard focus** and receives key presses. Tab and Shift-Tab move it, the arrow keys move it within a radio group, a mnemonic can move it, and a click gives it to the widget under the pointer.

## When the focus outline shows

The dotted focus outline tells keyboard users where they are. After a mouse click it only makes a button look selected, so Pushrod follows macOS, Windows, and the web (`:focus-visible`): the outline shows **after keyboard navigation** and hides after a click.

```mermaid
flowchart LR
    A[Focus moves] --> B{How?}
    B -->|Tab, arrow keys, mnemonic| C[Outline shows]
    B -->|Pointer press| D[Outline hides]
    C -->|Pointer press| D
    D -->|Tab, arrow keys, mnemonic| C
```

| Setting | Behavior |
| --- | --- |
| `FocusRing::Keyboard` (default) | The outline shows after keyboard navigation and hides after a pointer press. |
| `FocusRing::Always` | The outline always shows on the focused widget, even right after a click. |
| `FocusRing::Never` | The outline never shows. |

```rust
use pushrod::engine::Engine;
use pushrod::focus::FocusRing;

fn show_the_ring_after_clicks<S>(engine: &mut Engine<S>) {
    engine.set_focus_ring(FocusRing::Always);
}
```

Things to know:

- A widget that accepts text input (`TextField` and other editors) **always shows its caret and ring** when focused, whatever the setting.
- A Tab, a group arrow key, or a mnemonic counts as keyboard navigation even when focus does not move (a single control, or a mnemonic that presses a button). Return and Escape do not move focus, so they leave the outline as it is.
- `Engine::set_focus` and other programmatic changes keep whatever the last user input chose.
- Screen readers still hear every focus change; the setting only changes drawing.
- The engine queues `EngineEvent::FocusRingVisibilityChanged { visible }` whenever the outline appears or disappears, including when the setting changes.

Under the hood the engine sets `VisualState::FOCUS_HIDDEN` on the focused widget when the outline is hidden; `paint::state_overlay` skips the outline while it is set. A widget that draws its own focus look by returning `None` from `focus_rect` can check the flag the same way.

## Try it

Open the **Focus and Tab** page in the Pushrod Showcase. Click a button: it takes focus without an outline. Press Tab: the next control shows its outline. Click again: it hides. The check box on the page switches to `FocusRing::Always`.
