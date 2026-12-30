---
sidebar_position: 9.975
title: Toasts
description: "Short-lived messages in a corner of the window, with an optional action such as Undo, that stack and clear themselves."
---

# Toast notifications

A toast confirms something briefly, such as "Contact deleted" with **Undo**, without a dialog the user must dismiss. `ToastHost` (module `pushrod_extra_widgets::toasts`, registered as `extra.toasts`) shows toasts in a corner of the window, and each one goes away by itself.

![Three toasts stacked in the lower right-hand corner of a window: Saved contacts.prsc, Disk almost full with a yellow bar, and at the bottom Contact deleted with an Undo action](/img/screenshots/toasts.png)

```mermaid
stateDiagram-v2
    [*] --> Shown: ui.toast (ToastShown)
    Shown --> Paused: pointer over it, or focus in it
    Paused --> Shown: pointer and focus leave
    Shown --> [*]: timeout, or a newer toast needs the room (ToastClosed)
    Paused --> [*]: ×, Escape, or its action (ToastClosed)
```

## Showing one

Add one host to the window, call `install_toasts` once, and call `ui.toast` from any callback:

```rust checked title="src/notices.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod_extra_widgets::toasts::{Toast, ToastCallbacks, ToastHost, ToastKind, ToastUi};

/// Adds the window's toasts, and a Delete action that can be undone from one.
///
/// # Arguments
///
/// * `engine` - The engine to add them to; its state is the number of contacts.
pub fn build(engine: &mut Engine<u32>) {
    let host = engine.add_widget(ToastHost::new());
    let undo = engine.add_action(Action::new("_Undo"));
    let delete = engine.add_action(Action::new("_Delete"));

    engine.install_toasts(host);
    engine.on_action(undo, |contacts, _ui| *contacts += 1);
    engine.on_action(delete, move |contacts, ui| {
        if *contacts == 0 {
            ui.toast(Toast::new("No contacts left").kind(ToastKind::Warning));
            return;
        }

        *contacts -= 1;
        ui.toast(Toast::new("Contact deleted").action(undo));
    });
}
```

A plain text is a toast too: `ui.toast("Saved")`. `ui.toast` returns the toast's `ToastId`, or `None` if the window has no host.

| Method | What it does |
|---|---|
| `Toast::new(text)` | A toast with one short line of text. A longer text is cut with an ellipsis; a screen reader still reads all of it. |
| `.kind(kind)` | `ToastKind::Info` (a black bar, the default), `Success` (green), `Warning` (yellow), or `Error` (red). The bar is only a hint: the text must say what happened. |
| `.action(id)` | Offers an [action](../events/actions-and-keyboard-shortcuts.md) beside the text, under the action's label. A disabled action is left out, and one disabled while the toast shows goes away; the toast stays. |
| `.timeout(duration)` | How long it stays: 5 seconds by default, 10 with an action. |

| Host method | What it does |
|---|---|
| `ToastHost::new()` | Up to three toasts in the lower right-hand corner. |
| `.corner(corner)` | `ToastCorner::TopLeft`, `TopRight`, `BottomLeft`, or `BottomRight`. The newest toast is at the bottom in every corner. |
| `.max(n)` | How many show at once. One more makes the oldest leave. |
| `.shortcut(shortcut)` | The shortcut that goes to the newest toast, F8 by default. Set it before `install_toasts`. |

In a form file, `extra.toasts` takes the common properties, `corner` (`top_left`, `top_right`, `bottom_left`, or `bottom_right`), and `max`.

Use a toast for something the user may miss. For a question, or a problem that must be dealt with, use a dialog.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Pointer over a toast | Stops its time until the pointer leaves. |
| Click the action, or press its underlined letter | Runs the action and closes the toast. |
| Click × | Closes the toast. |
| F8 | Moves the focus to the newest toast: to its action, or to × when it has none. A toast's time stands still while the focus is in it. |
| Tab, then Return or Space | Moves between the action and ×, and chooses one. |
| Escape, with the focus in a toast | Closes it. |

When the toast with the focus closes, the focus goes back to where it was.

A screen reader reads a toast's text when it appears, after what it is already saying, and the focus does not move. A toast slides in from the side of the window; with [reduced motion](../concepts/animation.md) it appears in place.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ToastShown { id }` | A toast appears | `on_toast_shown(\|state, ui, id\| ..)` |
| `ToastAction { id, action }` | Its action is chosen | the action's own `on_action` |
| `ToastClosed { id, reason }` | It goes away: `Timeout`, `Dismissed` (× or Escape), `Replaced` by a newer one, or `Action` | `on_toast_closed(\|state, ui, id, reason\| ..)` |

These are [custom events](../events/custom-events.md); the callbacks come from the `ToastCallbacks` trait, implemented for `Engine`. `install_toasts` is what runs a chosen action.

`install_toasts` also shows notifications from `ui.notify` as toasts while the window has the focus; while it doesn't, they go to the operating system. See [Tray icon and notifications](../guides/tray-and-notifications.md).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Toasts**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Android snackbars, Windows and macOS in-app notifications, web toast libraries. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
