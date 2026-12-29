---
sidebar_position: 14
title: Tray icon and notifications
description: One notify call that shows a toast while the window is in front, and the operating system's notification while it is hidden or minimized.
---

# Tray icon and notifications

A toast reaches people only while they look at the window. An application that finishes a long task in the background, or receives a message, calls `ui.notify` instead, and Pushrod picks where the message goes:

- **The window has the keyboard focus:** a [toast](../extra-widgets/toasts.md), drawn by Pushrod in the window's corner.
- **The window is hidden, minimized, or behind another application:** the operating system's notification, drawn by the system with the application's icon. Clicking it raises the window.

![On the left, a visible application window with a toast reading "Sync finished" in its lower right corner, labelled ToastShown. On the right, a hidden window, and above it the system's notification with the title "Sync Tool" and the text "Sync finished", drawn by the operating system, labelled NotificationSent.](/img/screenshots/notifications.png)

Notifications live outside the window, where the operating system is in charge, so under the [design philosophy](../design-philosophy.md)'s boundary rule Pushrod supplies the content and lets the system draw it. Toasts stay Pushrod's own.

## Sending a notification

Add a `ToastHost` and call `install_toasts` once, as for any toast; that is also what shows notifications as toasts. Then call `ui.notify` from any callback:

```rust checked title="src/main.rs"
use pushrod::action::Action;
use pushrod::desktop::notify::Notification;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::geometry::size;
use pushrod_extra_widgets::toasts::{ToastCallbacks, ToastHost};

fn main() {
    // How many times the user clicked a system notification.
    let mut engine: Engine<u32> = Engine::new(size(640, 400), 30);
    let host = engine.add_widget(ToastHost::new());
    let open = engine.add_action(Action::new("_Open Folder"));

    engine.install_toasts(host);
    engine.on_action(open, |_clicks, _ui| {
        // Open the synced folder.
    });
    engine.on_start(move |_clicks, ui| {
        ui.notify(Notification::new("Sync Tool", "Sync finished").action(open));
    });
    engine.on_engine_event_filtered(
        &[EngineEventKind::NotificationActivated],
        |clicks, _ui, event| {
            if let EngineEvent::NotificationActivated { .. } = event {
                *clicks += 1;
            }
        },
    );
}
```

A `Notification` has:

| Field | Builder | What it is |
|---|---|---|
| `title` | `Notification::new(title, body)` | The first line of the system's notification, usually the application's name: `"Sync Tool"`. |
| `body` | `Notification::new(title, body)` | The message: `"Sync finished"`. A toast shows only this line, or the title when the body is empty. |
| `icon` | `.icon(path)` | A PNG file shown with the system's notification; without one, the application's own icon. macOS always shows the application's icon, and toasts show none. |
| `actions` | `.action(id)` | Registered actions offered as buttons, where the system shows buttons. A toast offers the first one. Unknown and disabled actions are left out. |

A plain string is a notification too: `ui.notify("Three files were skipped")`. `notify` returns the notification's `NotificationId`, and the notification is delivered once the callback has returned.

## Where a notification goes

```mermaid
flowchart TD
    N[ui.notify] --> R{route}
    R -->|ToastsOnly| T[A toast in the window]
    R -->|SystemOnly| S{the backend can send one, and under the rate limit?}
    R -->|Automatic| F{the window has the focus?}
    F -->|yes| T
    F -->|no| S
    S -->|yes| O[The system's notification: NotificationSent]
    S -->|no| T
    O -->|clicked| A[The window is raised: NotificationActivated]
```

`Engine::set_notification_route` (or `ui.set_notification_route` from a settings page) forces either destination:

| `NotificationRoute` | Goes to |
|---|---|
| `Automatic` (the default) | A toast while the window has the keyboard focus, the system's notification otherwise. |
| `ToastsOnly` | Always a toast. |
| `SystemOnly` | Always the system's notification, where the backend can send one. |

```rust
use pushrod::desktop::notify::NotificationRoute;

engine.set_notification_route(NotificationRoute::ToastsOnly);
```

A notification falls back to a toast whenever the system's can't be sent: the backend has none, the system refused it (the reason is logged as a warning), or the rate limit was reached. `ui.has_system_notifications()` says whether the backend sends them, so a settings page can offer `SystemOnly` only where it makes a difference.

## Clicks and buttons

Clicking a system notification raises the window (shows it, restores it if it was minimized, and brings it to the front) and emits the [engine event](../events/engine-events.md) `NotificationActivated { id, action }`. `action` is `None` for a click on the notification itself, or the action of the button clicked, which has already run its `on_action` callbacks. A notification shown as a toast emits the toast's own events (`ToastShown`, `ToastClosed`), and its button runs its action the same way.

| Platform | Notification | Clicks reported | Buttons |
|---|---|---|---|
| Linux and the BSDs | The desktop's notification server, over D-Bus | Yes | Yes, where the server shows them |
| Windows | A toast notification in the Action Center | Yes | Yes |
| macOS | The notification center | No: clicking brings the application forward, without `NotificationActivated` | No |

## Turning system notifications on

System notifications come from the `pushrod-sdl3` backend's `notifications` feature, which uses the [`notify-rust`](https://crates.io/crates/notify-rust) crate. Without the feature, and on `pushrod-sdl2` and the headless backend, every notification is a toast:

```toml title="Cargo.toml"
[dependencies]
pushrod-sdl3 = { version = "1.0", features = ["notifications"] }
```

Nothing extra is needed to build. At run time, Linux needs a notification server, which every desktop has.

On **Windows**, a notification is shown under an application ID. Until the application is packaged with its own (Chassis's packaging registers one), Windows shows Windows PowerShell's name and icon on it.

## Respecting the system

- **When the user has turned notifications off** for the application, or turned on Do Not Disturb, the system shows nothing. Pushrod doesn't work around it.
- **Never a flood:** Pushrod sends at most 5 system notifications in 30 seconds. Past that, a notification is a toast instead.

## Trying it

The [Extra Showcase](../extra-widgets/extra-showcase.md)'s **Toasts** page has a **Notify in 5 s** button. Run it on SDL3 with the system's notifications:

```bash
cargo run -p pushrod-extra-showcase --features notifications
```

**Click *Notify in 5 s*** and stay in the window: a toast reading "Sync finished" appears. **Click it again, then switch to another window** within 5 seconds: the system's notification appears instead. Tick *Engine events* in the event log to see `NotificationSent` and, after clicking the notification, `NotificationActivated`.

In tests, a backend that implements `Backend::has_system_notifications` and `Backend::send_notification` stands in for the system, and delivers `InputEvent::NotificationActivated` to pretend a click (see `tests/notifications.rs` in the repository).

## Tray icon

A tray icon with Pushrod's own artwork and a Pushrod-drawn menu is planned for the SDL3 backend ([#481](https://github.com/KenSuenobu/rust-pushrod/issues/481)), so an application can keep running with its window closed.

## See also

- [Toasts](../extra-widgets/toasts.md): the messages drawn in the window.
- [Engine events](../events/engine-events.md): `NotificationSent` and `NotificationActivated`.
- [Backends](../platforms/backends.md): which backend sends system notifications.
- API reference: `pushrod::desktop::notify` (`Notification`, `NotificationId`, `NotificationRoute`), `Ui::notify`, `Ui::notification_route`, `Ui::set_notification_route`, `Ui::has_system_notifications`, `Engine::set_notification_route`, `Engine::notification_route`, `Engine::has_system_notifications`, `Engine::on_notification_toast`, `Backend::has_system_notifications`, `Backend::send_notification`, `InputEvent::NotificationActivated`.
