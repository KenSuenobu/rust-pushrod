# On-screen keyboard and numeric keypad: widget roadmap

> **Issue:** [#786](https://github.com/KenSuenobu/rust-pushrod/issues/786) (extra-widgets 7.12) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/onscreen-keyboard.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Touch keyboards for kiosks and embedded panels: a full keyboard and a numeric keypad.

Touch kiosks and embedded panels have no physical keyboard.

*Ideas from:* the touch keyboards of iOS, Android, and Windows tablet mode, GNOME's Onboard and Caribou, the Qt Virtual Keyboard, and the numeric keypads of kiosks, ATMs, and point-of-sale terminals. Names, look, and behavior are Pushrod's own.

## What it does

`OnscreenKeyboard` draws the keys of a `KeyboardLayout` and types into the focused `Widget`.

- **Layouts from data**: a layout is text: named pages of rows of keys, with special keys in braces and widths after `*`. `KeyboardLayout::us_english()` has `letters`, `shift`, and `symbols` pages; `KeyboardLayout::numeric_keypad()` has one `digits` page.
- **Typing as a physical keyboard would**: a key sends the key press, the text, and the key release with `EventCtx::send_input`, and the engine routes them as typed input, so filters, shortcuts, Tab, and the field's own events behave as they do for typing. Back, Return, and Tab send their keys only.
- **Shift and symbols**: Shift shows capitals for one key, a second tap locks them, a third goes back; `?123` shows the symbols page and `ABC` comes back.
- **Focus**: the keyboard takes no focus, and a tap leaves the focus in the field (`Behavior::NO_FOCUS_ON_PRESS`). With `follow_focus`, it shows itself while a text editor has the focus and hides otherwise (`EventCtx::text_input_wanted`).

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.12: On-screen keyboard and numeric keypad](../mockups/xw-7.12-1.png)

Drawn flat, in the standard Pushrod style: a gray tray with a one-pixel border, white keys with one-pixel black borders and centered labels, a held key inverted, and Shift inverted while on, with a bar under its label while locked. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `KeyTapped { id, key, text }` | The user tapped a key that types or sends a key | `on_key_tap(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Typing on the keyboard enters text in the focused field
- [x] The keypad enters numbers
- [x] It shows and hides with focus when enabled

## Depends on

Nothing.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using the public APIs of `pushrod` and `pushrod-widgets`. Three small additions to `pushrod` make it possible: `EventCtx::send_input`, `EventCtx::text_input_wanted`, and `Behavior::NO_FOCUS_ON_PRESS`.
- **Modules:** `pushrod-extra-widgets/src/onscreen_keyboard.rs (new)`, with the layouts in `onscreen_keyboard/layout.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
