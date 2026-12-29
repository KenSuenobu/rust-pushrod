---
sidebar_position: 14.5
title: Switch
description: A labeled on/off switch with a sliding knob, toggled by click, drag, or Space.
---

# Switch

`Switch` (module `pushrod_widgets::switch`): a label followed by an on/off track with a sliding knob, for settings that take effect immediately. The track is white with the knob at the left when off, and black with the knob at the right when on.

![A Switch tile: Wi-Fi off, Bluetooth on, a disabled switch, and one with a long label](/img/screenshots/switch.png)

## Creating it

```rust checked title="src/network.rs"
use pushrod_widgets::switch::Switch;

/// A fictional network settings form: one switch off, one on.
pub fn network_switches() -> (Switch, Switch) {
    let wifi = Switch::new("Wi-Fi").at(20, 20).size(200, 24);
    let bluetooth = Switch::new("Bluetooth").at(20, 54).size(200, 24).checked(true);
    (wifi, bluetooth)
}
```

Listen for changes with `engine.on_toggle(id, |state, ui, checked| ..)`.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Switch::new(label)` | `impl Into<String>` | required | The text before the track. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `150, 24` | Width and height in pixels. The track sits at the right-hand end; the label fills the rest. |
| `font(font)` | `Font` | default font | The label's font. |
| `font_color(color)` | `Color` | black | The label's color. |
| `checked(bool)` | `bool` | `false` | Starts on. |

## Methods

| Method | Does |
|---|---|
| `is_checked()` / `set_checked(bool)` | The state. `set_checked` emits no event. |
| `set_text(text)` / `get_text()` | The label. |
| `toggle(ctx)` | Flips the switch as a click would and emits `Toggled`. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::Toggled { id, checked }` | The state changes by click, drag, Space, or mnemonic; `checked` is the new state. | `engine.on_toggle(id, ..)` |
| `Event::FocusGained` / `FocusLost { id }` | Keyboard focus moves to or from it. | `engine.on_focus_change(id, ..)` |

## How it toggles

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> On: click, Space, or drag right
    On --> Off: click, Space, or drag left
```

## Notes

- Clicking **anywhere** on the widget, label included, toggles it. The click only counts if the mouse button is released while still over the switch.
- Pressing and moving the pointer more than a few pixels starts a drag: the knob follows the pointer to the side it is on, and the switch takes that side when the button is released. Dragging back to the side it started on changes nothing and emits nothing.
- With the keyboard focus, Space toggles it, and a black dotted outline surrounds the track.
- A disabled switch is dimmed by the core and ignores clicks and keys.
- A `_` before a character in the label (`Switch::new("_Wi-Fi")`) underlines it, and Alt plus that letter toggles the switch. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).
- Screen readers announce it as a toggle with the label as its name.

## Design credits

Inspired by: GTK switches; mobile settings switches. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
