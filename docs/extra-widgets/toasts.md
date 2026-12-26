# Toast notifications: widget roadmap

> **Issue:** [#477](https://github.com/KenSuenobu/rust-pushrod/issues/477) (extra-widgets 6.11) · **Epic 6:** Dialogs and assistants · **Milestone:** Extra widgets 2: everyday controls and pickers · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/toasts.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Short-lived messages in a corner of the window, with an optional action such as Undo, that stack and clear themselves.

Applications need to confirm actions briefly (Saved, Deleted, with Undo) without a dialog the user must dismiss. The message bar (Pushrod 2.20) stays inline until closed; there is nothing transient.

*Ideas from:* Android snackbars, Windows and macOS in-app notifications, web toast libraries. Names and behavior are Pushrod's own.

## What it does

`ToastHost` in a corner of the window (bottom right by default), drawn by Pushrod: `ui.toast(text)` with an optional action (a Pushrod action, 9.5) and a kind (info, success, warning, error: a colored edge bar, with the text carrying the meaning). Toasts disappear after a timeout (default 5 s, longer with an action), pause while hovered or focused, and close with ×; several stack with the newest at the bottom, up to a maximum (default 3). They slide in using Pushrod animation (1.34, #469), instantly with reduced motion; no fades. A shortcut moves focus to the newest toast; screen readers announce them politely.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![6.11: Toast notifications](../mockups/xw-6.11-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ToastShown { id }` | A toast appears | `on_toast_shown(..)` |
| `ToastAction { id, action }` | Its action is chosen | the action's own callback |
| `ToastClosed { id, reason }` | Timeout, × or Escape, replaced, or its action chosen | `on_toast_closed(..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- composite parts the application can retrieve and modify ([Pushrod 5.2](https://github.com/KenSuenobu/rust-pushrod/issues/57))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Appears, runs its action, closes after its timeout
- [x] Hover pauses the timeout
- [x] Several stack; the oldest leaves first
- [x] Announced by screen readers
- [x] Keyboard reachable
- [x] No sliding with reduced motion
- [x] Registered as `extra.toasts` with a page in the Pushrod Showcase (1.2)

## Depends on

Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 9.5 [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/toasts.rs (new)`, `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.

