---
sidebar_position: 14
title: Tray icon and notifications
description: Keep an application within reach while its window is closed or in the background, with a system tray icon and menu, and one notify call that shows a toast or the operating system's notification.
---

# Tray icon and notifications

Applications that keep running in the background (sync tools, timers, monitors, chat) need a way to be reached while their window is closed: an icon in the system tray, and [notifications](#notifications) for what happens meanwhile. The system tray is the notification area on Windows, the menu bar extras on macOS, and status icons on Linux.

The tray lives outside the application's window, where the operating system is in charge. Pushrod works with the system there, and supplies its own artwork where it can: the icon is the application's own image, given at 1x and 2x so it is sharp at every scale factor, and the menu is built from the same items and actions as the application's other menus.

The sample sync tool on macOS, while syncing and while paused, with its window closed:

![The tray icon while syncing: a black square in a white square with a black outline.](/img/screenshots/tray-icon.png) ![The tray icon while paused: two black bars in the same white square.](/img/screenshots/tray-icon-paused.png)

![The icon's menu, drawn by macOS: Open Sync Tool, Pause syncing, a divider, Settings…, and Quit.](/img/screenshots/tray-menu.png)

## Which backends have a tray

| Backend | Tray icon | Menu |
|---|---|---|
| `pushrod-sdl3` | Shown with SDL3's tray API | The system's tray menu, built from the same items: SDL3 (3.4) reports no left click on the icon, so Pushrod can't open its own menu there |
| `pushrod-sdl2` | None: `Tray::is_supported()` is `false` | None |
| Headless (tests) | Recorded, when the test sets `tray_supported` | Recorded in `tray_menu` |

On Linux, tray support varies by desktop: some hide status icons unless an extension is installed. When the desktop has no tray, `Tray::is_supported()` is `false`, so the application can keep its window open instead.

## Show a tray icon

Build a `Tray` with your artwork and a tooltip, give it a menu, and hand it to the window with `Engine::set_tray`. The run loop shows it before the first frame, before the `on_start` callbacks run.

- **`TrayIcon::new(image)`** names the image at 1x, and **`with_high_density(image)`** the same picture drawn at twice the size. Each is a file path or an [image resource](../forms/resources.md) key from `pushrod::image_data`. The backend picks the 2x image from a scale factor of 1.5.
- **`Tray::set_menu(items)`** takes the same `MenuItem`s as a menu resource (`MenuItem::command`, `MenuItem::Separator`, `MenuItem::submenu`, `with_enabled`, `with_check`), so `resource.items.clone()` shares a menu you already have.
- **`Tray::set_icon(icon)`** and **`set_tooltip(text)`** change the status (syncing, paused, error). A `Tray` is a handle: keep a clone in a callback and call them from there. Each change reaches the system before the next frame.
- **`Engine::remove_tray()`** (or `Ui::remove_tray()`) takes the icon away.

Choosing a menu item triggers the registered [action](../events/actions-and-keyboard-shortcuts.md) whose name is the item's `action`: its `on_action` callbacks run, and `EngineEvent::ActionInvoked` is emitted. `Event::Triggered { action, .. }` is emitted with the name too, from the root widget, so an item needs no registered action. A disabled item can't be chosen, and a choice for a name the tray's menu no longer has is ignored.

## Keep running with the window closed

A tray application hides its window rather than closing it. Answer `CloseDecision::Stay` in `on_close_request` and call `ui.set_window_visible(false)`; a menu item calls `ui.set_window_visible(true)` to bring it back. When the tray isn't supported, let the window close, as there would be no way back to it.

```rust checked title="src/main.rs"
use pushrod::action::Action;
use pushrod::desktop::{Tray, TrayIcon};
use pushrod::engine::{CloseDecision, Engine};
use pushrod::form::MenuItem;
use pushrod::geometry::size;

/// Whether the tray's Quit was chosen, so closing really closes.
#[derive(Default)]
struct SyncTool {
    quitting: bool,
}

/// Builds the sync tool's window and tray; pass the engine to `pushrod_sdl3::run`.
fn sync_tool() -> Engine<SyncTool> {
    let tray = Tray::new(
        TrayIcon::new("assets/sync.png").with_high_density("assets/sync@2x.png"),
        "Sync Tool: syncing",
    );

    tray.set_menu(vec![
        MenuItem::command("Open Sync Tool", "open"),
        MenuItem::command("Pause syncing", "pause"),
        MenuItem::Separator,
        MenuItem::command("Settings…", "settings"),
        MenuItem::command("Quit", "quit"),
    ]);

    let mut engine: Engine<SyncTool> = Engine::new(size(360, 120), 30);
    let open = engine.add_action(Action::new("Open Sync Tool").named("open"));
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
    let quit = engine.add_action(Action::new("Quit").named("quit"));
    let status = tray.clone();
    let shown = tray.clone();

    engine.on_action(open, |_, ui| ui.set_window_visible(true));
    engine.on_action(pause, move |_, _ui| {
        status.set_icon(TrayIcon::new("assets/paused.png").with_high_density("assets/paused@2x.png"));
        status.set_tooltip("Sync Tool: paused");
    });
    engine.on_action(quit, |tool, ui| {
        tool.quitting = true;
        ui.quit();
    });

    // Closing hides the window while the tray icon shows; without a tray, it quits.
    engine.on_close_request(move |tool, ui| {
        if tool.quitting || !shown.is_supported() {
            CloseDecision::Close
        } else {
            ui.set_window_visible(false);
            CloseDecision::Stay
        }
    });
    engine.set_tray(tray);
    engine
}
```

The repository's sample sync tool runs the same way on SDL3, with artwork it draws at 16 and 32 pixels:

```bash
cargo run -p pushrod-sdl3 --example sync_tool
```

```mermaid
sequenceDiagram
    participant App as Application
    participant Engine
    participant Backend as SDL3 backend
    participant OS as System tray
    App->>Engine: set_tray(tray)
    Engine->>Backend: show_tray(tray)
    Backend->>OS: icon (1x or 2x), tooltip, menu
    Engine-->>App: TrayUpdated { shown }
    OS->>Backend: menu entry chosen
    Backend->>Engine: TrayItemChosen { action }
    Engine-->>App: ActionInvoked, on_action, Triggered { action }
    App->>Engine: tray.set_icon(paused)
    Engine->>Backend: show_tray(tray)
```

## Events

| Event | When |
|---|---|
| `EngineEvent::TrayUpdated { shown }` | The run loop gave the tray to the backend: when it was set, and after each change. `shown` is `false` without a tray. |
| `EngineEvent::TrayRemoved` | `remove_tray` took the icon away. |
| `EngineEvent::TrayClicked { button }` | The icon was clicked, on a backend that reports clicks on it (SDL3 3.4 reports none). |
| `EngineEvent::TrayDoubleClicked` | The icon was double-clicked, on a backend that reports it. |
| `EngineEvent::WindowVisibilityChanged { visible }` | `set_window_visible` hid or showed the window. |
| `Event::Triggered { action, .. }` | A tray menu item was chosen. |

See [Engine events](../events/engine-events.md) for every engine event.

## Try it in the Showcase

Run the Showcase on SDL3 and open the **Tray Icon** page:

```bash
cargo run -p pushrod-showcase --no-default-features --features sdl3
```

**Click *Show tray icon***, then open the icon's menu from the system tray: **Pause syncing** changes the icon to the paused artwork, and the page shows the last item chosen. Under SDL2 the page says the tray is unsupported.

## Notifications

A toast reaches people only while they look at the window. An application that finishes a long task in the background, or receives a message, calls `ui.notify` instead, and Pushrod picks where the message goes:

- **The window has the keyboard focus:** a [toast](../extra-widgets/toasts.md), drawn by Pushrod in the window's corner.
- **The window is hidden, minimized, or behind another application:** the operating system's notification, drawn by the system with the application's icon. Clicking it raises the window.

![On the left, a visible application window with a toast reading "Sync finished" in its lower right corner, labelled ToastShown. On the right, a hidden window, and above it the system's notification with the title "Sync Tool" and the text "Sync finished", drawn by the operating system, labelled NotificationSent.](/img/screenshots/notifications.png)

Notifications live outside the window, where the operating system is in charge, so under the [design philosophy](../design-philosophy.md)'s boundary rule Pushrod supplies the content and lets the system draw it. Toasts stay Pushrod's own.

### Sending a notification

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

### Where a notification goes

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

### Clicks and buttons

Clicking a system notification raises the window (shows it, restores it if it was minimized, and brings it to the front) and emits the [engine event](../events/engine-events.md) `NotificationActivated { id, action }`. `action` is `None` for a click on the notification itself, or the action of the button clicked, which has already run its `on_action` callbacks. A notification shown as a toast emits the toast's own events (`ToastShown`, `ToastClosed`), and its button runs its action the same way.

| Platform | Notification | Clicks reported | Buttons |
|---|---|---|---|
| Linux and the BSDs | The desktop's notification server, over D-Bus | Yes | Yes, where the server shows them |
| Windows | A toast notification in the Action Center | Yes | Yes |
| macOS | The notification center | No: clicking brings the application forward, without `NotificationActivated` | No |

### Turning system notifications on

System notifications come from the `pushrod-sdl3` backend's `notifications` feature, which uses the [`notify-rust`](https://crates.io/crates/notify-rust) crate. Without the feature, and on `pushrod-sdl2` and the headless backend, every notification is a toast:

```toml title="Cargo.toml"
[dependencies]
pushrod-sdl3 = { version = "1.0", features = ["notifications"] }
```

Nothing extra is needed to build. At run time, Linux needs a notification server, which every desktop has.

On **Windows**, a notification is shown under an application ID. Until the application is packaged with its own (Chassis's packaging registers one), Windows shows Windows PowerShell's name and icon on it.

### Respecting the system

- **When the user has turned notifications off** for the application, or turned on Do Not Disturb, the system shows nothing. Pushrod doesn't work around it.
- **Never a flood:** Pushrod sends at most 5 system notifications in 30 seconds. Past that, a notification is a toast instead.

### Try notifications in the Extra Showcase

The [Extra Showcase](../extra-widgets/extra-showcase.md)'s **Toasts** page has a **Notify in 5 s** button. Run it on SDL3 with the system's notifications:

```bash
cargo run -p pushrod-extra-showcase --features notifications
```

**Click *Notify in 5 s*** and stay in the window: a toast reading "Sync finished" appears. **Click it again, then switch to another window** within 5 seconds: the system's notification appears instead. Tick *Engine events* in the event log to see `NotificationSent` and, after clicking the notification, `NotificationActivated`.

In tests, a backend that implements `Backend::has_system_notifications` and `Backend::send_notification` stands in for the system, and delivers `InputEvent::NotificationActivated` to pretend a click (see `tests/notifications.rs` in the repository).

## See also

- [Toasts](../extra-widgets/toasts.md): the messages drawn in the window.
- [Engine events](../events/engine-events.md): `NotificationSent` and `NotificationActivated`.
- [Backends](../platforms/backends.md): which backend sends system notifications.
- API reference: `pushrod::desktop::notify` (`Notification`, `NotificationId`, `NotificationRoute`), `Ui::notify`, `Ui::notification_route`, `Ui::set_notification_route`, `Ui::has_system_notifications`, `Engine::set_notification_route`, `Engine::notification_route`, `Engine::has_system_notifications`, `Engine::on_notification_toast`, `Backend::has_system_notifications`, `Backend::send_notification`, `InputEvent::NotificationActivated`.
