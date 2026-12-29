---
sidebar_position: 14
title: Tray icon and notifications
description: Put an icon with a menu in the system tray, so a program can be reached while its windows are closed.
---

# Tray icon and notifications

A program that keeps working in the background (a sync tool, a timer, a monitor) needs a way to be reached while its window is closed. A `Tray` puts an icon in the menu bar on macOS, the notification area on Windows, or among the status icons on Linux, with a menu that runs the program's actions.

![The sync tool example's icon in the macOS menu bar: a black square ring on a white square with a black outline.](/img/screenshots/tray-icon.png)

![The menu under the icon: Open Sync Tool, Pause syncing, a divider, Settings..., and Quit.](/img/screenshots/tray-menu.png)

:::note[SDL3 only]
The tray needs `pushrod-sdl3`. `pushrod-sdl2` has the same `Application::open_tray`, so an application builds with either backend, but there it always fails and `Tray::is_supported()` is `false`.
:::

## Try it

```bash
cargo run -p pushrod-sdl3 --example sync_tool
```

**Close the window**: the program keeps running. **Click the icon** and choose *Pause syncing*: the icon changes, and the item becomes *Resume syncing*. *Open Sync Tool* brings the window back.

The Showcase's **Tray Icon** page shows an icon, changes its picture, and tells what was chosen. Run it on SDL3 with `cargo run -p pushrod-showcase --no-default-features --features sdl3`.

![The Showcase's Tray Icon page: Show icon and Remove icon buttons, the four pictures (idle, syncing, paused, error) with a button under each, and a line that reads "Tray: no icon yet".](/img/screenshots/showcase-page-tray-icon.png)

## The tray has its own engine

Actions, timers, and callbacks belong to an `Engine`, and a window's engine ends with its window. So the tray has one of its own, without a window. It shares the application state with the windows, and it is the place for work that goes on while no window is open.

```mermaid
flowchart LR
    M[MenuResource] -->|action names| E[Tray's engine]
    E -->|labels, enabled, checked| I[Icon and menu]
    I -->|choice| E
    E -->|ActionInvoked, on_action| S[Application state]
    W[Window engines] --> S
    S -->|Tray::set_icon| I
```

The menu is a [menu resource](../forms/resources.md), built in code or loaded from a resource file. Each command names an [action](../events/actions-and-keyboard-shortcuts.md) of the tray's engine and follows it: change the action's label, or enable, disable, check, or uncheck it, and the menu shows it.

```rust checked title="src/background.rs"
use pushrod::action::Action;
use pushrod::desktop::tray::Tray;
use pushrod::form::{MenuItem, MenuKind, MenuResource};
use pushrod::prelude::*;
use std::time::Duration;

pub struct SyncTool {
    /// Kept here so that any callback can change the icon.
    pub tray: Tray,
    pub paused: bool,
    pub files: u32,
}

/// Describes the icon and its menu.
pub fn tray() -> Tray {
    Tray::new("assets/tray/syncing.png", "Sync Tool").menu(MenuResource::new(
        MenuKind::Context,
        vec![
            MenuItem::command("Pause syncing", "pause"),
            MenuItem::Separator,
            MenuItem::command("Quit", "quit"),
        ],
    ))
}

/// Builds the tray's engine.
pub fn background() -> Engine<SyncTool> {
    // Nothing is drawn, so the size doesn't matter.
    let mut engine: Engine<SyncTool> = Engine::new(size(1, 1), 30);
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
    let quit = engine.add_action(Action::new("Quit").named("quit"));

    engine.on_action(pause, move |tool, ui| {
        tool.paused = !tool.paused;

        let (icon, label) = if tool.paused {
            ("assets/tray/paused.png", "Resume syncing")
        } else {
            ("assets/tray/syncing.png", "Pause syncing")
        };

        tool.tray.set_icon(icon);
        ui.set_action_label(pause, label);
    });
    engine.on_action(quit, |_, ui| ui.quit());

    // Runs whether a window is open or not.
    engine.on_timer(Duration::from_secs(1), true, |tool, _ui| {
        if !tool.paused {
            tool.files += 1;
            tool.tray.set_tooltip(format!("{} files synced", tool.files));
        }
    });
    engine
}
```

Open the tray before the loop runs, and let the application outlive its last window:

```rust title="src/main.rs"
use pushrod::desktop::tray::Tray;
use pushrod_sdl3::Application;

let tray = tray();
let mut app = Application::new(SyncTool { tray: tray.clone(), paused: false, files: 0 })?;

if Tray::is_supported() {
    app.open_tray(background(), &tray)?;
    app.set_quit_on_last_window_closed(false);
}

app.open_window(main_window(), options)?;
app.run();
```

The whole program is [`sync_tool.rs`](https://github.com/KenSuenobu/rust-pushrod/blob/main/pushrod-sdl3/examples/sync_tool.rs).

## Methods

| Method | What it does |
|---|---|
| `Tray::new(icon, tooltip)` | Describes an icon. Nothing shows until it is opened. |
| `menu(resource)` | Sets the menu. |
| `Tray::is_supported()` | Whether an icon can be shown. Ask after creating the `Application`. |
| `set_icon(icon)`, `set_tooltip(text)` | Change the picture and the text, from any callback, through any clone of the `Tray`. |
| `close()` | Takes the icon away and ends its engine. The same `Tray` can be opened again. |
| `Application::open_tray(engine, &tray)` | Shows the icon before the loop runs. |
| `ui.app().open_tray(engine, &tray)` | Shows it from a callback, for example when the user turns it on in the settings. |

An application has one tray icon at a time.

## The picture

`icon` is an image file's path, an image resource's key, or an `image_data` key. Give one square picture big enough for a 2x display and the system scales it down: 44 by 44 pixels on macOS, where the icon is 22 points, and at least 32 by 32 elsewhere. The menu bar can be light or dark, so a picture with an outline shows on both.

If a new picture can't be loaded, the old one stays, and the tray's engine gets `EngineEvent::Error`.

## Events

The tray's engine receives:

| Event | When |
|---|---|
| `EngineEvent::WindowOpened` | The icon shows. |
| `EngineEvent::ActionInvoked { action }` | An item was chosen. The action's `on_action` callbacks run too. |
| `EngineEvent::WindowClosed` | The icon is gone. It is the last event. |

If `ui.app().open_tray` fails, the window that asked gets `EngineEvent::Error`.

## When the application ends

The icon doesn't keep the application running by itself. With the default settings the application still ends with its last window, and the icon goes with it. After `set_quit_on_last_window_closed(false)` it runs until a callback calls `ui.quit()`, or the user quits it. Always give the menu a *Quit* item then.

## Platforms

| Platform | Notes |
|---|---|
| macOS | The icon is in the menu bar. |
| Windows | The icon is in the notification area, and may start in its overflow. |
| Linux and BSD | Needs GTK 3 and the AppIndicator library (`libayatana-appindicator3`); without them `is_supported()` is `false`. There is no tooltip. Some desktops hide status icons: GNOME needs an extension. Pushrod can't detect that, so give the user another way in, such as starting the program again. |

The tray's engine can't open web addresses or show dialogs, because it has no window. Open a window from the action and do it there.

## Planned

- **A menu drawn by Pushrod.** The system draws the tray's menu today. SDL 3.4 doesn't report clicks on the icon, so Pushrod can't open its own menu there, or tell the application about a click. SDL 3.6 adds that; see [#481](https://github.com/KenSuenobu/rust-pushrod/issues/481). The menu's definition stays the same.
- **System notifications** ([#482](https://github.com/KenSuenobu/rust-pushrod/issues/482)). Until then, [toasts](../extra-widgets/toasts.md) reach the user while a window is visible.

## See also

- [Multiple windows](../concepts/multiple-windows.md): opening and closing windows from callbacks.
- [Actions and keyboard shortcuts](../events/actions-and-keyboard-shortcuts.md).
- API reference: `pushrod::desktop::tray`, `pushrod_sdl3::Application::open_tray`, `App::open_tray`.

## Design credits

Inspired by: system trays and menu bar extras on Windows, macOS, and Linux. Names, look, and behavior are Pushrod's own.
