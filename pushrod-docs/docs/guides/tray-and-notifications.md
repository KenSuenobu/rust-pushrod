---
sidebar_position: 14
title: Tray icon and notifications
description: Keep an application within reach while its window is closed, with an icon in the system tray that shows Pushrod's own artwork and a menu built from the application's actions.
---

# Tray icon and notifications

Applications that keep running in the background (sync tools, timers, monitors, chat) need a way to be reached while their window is closed: an icon in the system tray. That is the notification area on Windows, the menu bar extras on macOS, and status icons on Linux.

The tray lives outside the application's window, where the operating system is in charge. Pushrod works with the system there, and supplies its own artwork where it can: the icon is the application's own image, given at 1x and 2x so it is sharp at every scale factor, and the menu is built from the same items and actions as the application's other menus.

![A tray icon and its menu. Left: a desktop whose application window is hidden, with a white square-in-a-frame icon highlighted among the status icons beside the clock. Right: the same icon clicked, and a menu above it with Open Sync Tool, Pause syncing (highlighted), a divider, Settings… and Quit. Under it: TrayClicked; then Triggered(pause).](/img/screenshots/tray-icon.png)

*The roadmap mockup, until a screenshot of the running example replaces it.*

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

System notifications, one call that shows a toast while the window is visible and the system's notification while it isn't, are planned (roadmap 10.8).
