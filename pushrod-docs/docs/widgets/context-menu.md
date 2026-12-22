---
sidebar_position: 18.91
title: Context Menu
description: A menu that opens where the user clicked, on a right click, a long press, or the Menu key, for commands that apply to one object.
---

# Context Menu

A context menu holds the commands that apply to one object, such as a list row or a text selection, and appears where the user asked for it. It is a [`Menu`](menu-bar-and-menus.md) (module `pushrod_widgets::menu`) opened at the pointer in the overlay layer, so it looks and behaves like the menus of a menu bar: the same items, separators, check and radio items, submenus, [actions](../events/actions-and-keyboard-shortcuts.md), and keys.

![The Context Menu page of the showcase: a list of fruit, a status line, and the menu that a right click opens](/img/screenshots/showcase-page-context-menu.png)

## How it opens

| The user | Where the menu opens |
|---|---|
| Clicks the secondary (right) mouse button | At the pointer |
| Holds one finger still on a touch screen for half a second (a long press) | At the finger |
| Presses the Menu key, or Shift+F10, while a widget has the keyboard | Just inside the upper left-hand corner of that widget |

Each of these makes the core emit `ContextMenuRequested { id, position }` for the widget under the pointer (or the focused widget). `ContextMenus` turns it into an open menu:

```mermaid
flowchart LR
    A[Right click, long press, or Menu key] --> B[ContextMenuRequested]
    B --> C{Static or dynamic?}
    C -->|set_context_menu| D[Open the stored Menu]
    C -->|on_context_menu| E[Callback returns Option of Menu]
    E -->|Some| D
    E -->|None| F[Nothing opens]
```

A request over a widget with no context menu of its own goes to its nearest ancestor that has one, so a menu set on a list covers all of its rows. No request is made over an open menu, or over a widget blocked by a modal dialog.

## Creating it

`ContextMenus` is a trait on `Engine`; bring it into scope with `use pushrod_widgets::menu::ContextMenus`.

```rust checked title="src/row_menu.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem};

/// Gives a fictional file row two context menus: a fixed one, and one built on demand.
pub fn add_menus(engine: &mut Engine<Vec<String>>, row: WidgetId, other_row: WidgetId) {
    // The same menu every time.
    let menu = engine.set_context_menu(
        row,
        Menu::new("")
            .item(MenuItem::new("_Open"))
            .item(MenuItem::new("_Rename"))
            .separator()
            .item(MenuItem::new("_Delete")),
    );
    let open = engine.widgets().get_as::<Menu>(menu).map(Menu::items).unwrap_or_default()[0];

    engine.on_click(open, |log, _ui| log.push("open".to_string()));

    // A menu built each time it is asked for: `None` opens nothing.
    engine.on_context_menu(other_row, |log, _ui, at| {
        log.push(format!("asked at {}, {}", at.x, at.y));

        (at.x > 0).then(|| Menu::new("").item(MenuItem::new("_Properties")))
    });
}
```

## Methods

| Method | Does |
|---|---|
| `Engine::set_context_menu(id, menu)` | Gives a widget a menu that is always the same. The menu is added to the window, hidden, and its ID is returned so its items can be retrieved. The menu's title is not shown. |
| `Engine::on_context_menu(id, callback)` | Builds the menu each time it is requested. The callback gets the application state, a `Ui`, and the point in window coordinates, and returns `Some(menu)` to open it or `None` to open nothing. The menu built for the previous request is removed first. |
| `open_context_menu(cache, menu, at)` | Opens a `Menu` that is already in the cache at a point, for code that handles `ContextMenuRequested` itself. |
| `Engine::on_context_request(id, callback)` | The core callback underneath: runs when a context menu is requested over a widget, with the point. |

## Mouse and keyboard

Once open, the menu works like any other: move the pointer over an item and release the button on it, or click it; use Up, Down, Home, End, Return, Space, and an item's mnemonic; Escape closes it. A press outside the menu closes it without choosing. Choosing an item closes the menu and emits the item's `Clicked` (or `Toggled`) and `Triggered`.

A right click while a context menu is open closes it and opens a new one at the new point. The menu moves as little as it must to stay inside the window.

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `ContextMenuRequested { id, position }` | Secondary click, long press, or the Menu key (or Shift+F10) | `on_context_request(id, ..)`, `on_context_menu(id, ..)` |
| `EngineEvent::MenuOpened` / `MenuClosed` | The menu opens or closes | `on_event` |
| `Clicked` / `Toggled` / `Triggered` | An item is chosen | `on_click(item, ..)`, `on_toggle(item, ..)`, `on_action(..)` |
| `EngineEvent::TouchRecognized { gesture: TouchGesture::LongPress, .. }` | A finger rests for the long-press delay | `on_engine_event` |

## Notes

- **Drawn like a menu.** A context menu is a `Menu`, so it is drawn flat: a white box, a one-pixel black border, the highlighted row inverted.
- **Keyboard requests.** The Menu key is `Key::Menu` (the SDL2 backend maps the Application key to it). The request goes to the widget with the keyboard, so give the widget `Behavior::FOCUSABLE` for it to be reachable with Tab.
- **A long press is not a tap.** Once a long press has asked for a menu, lifting the finger does not click.
- **Fictional data.** The samples use made-up names only.

## Design credits

Inspired by: Contextual menus on the Mac, Windows, Qt, and GTK; fixed mouse-button roles on Intergraph workstations. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Highlighting the first item when the menu was opened with the keyboard.
- The standard menu of the [text field](text-field.md) (Cut, Copy, Paste, Delete, Select All) is a separate ticket that builds on this one.

## Try it

The Pushrod Showcase has a Context Menu page: `cargo run -p pushrod-showcase`, then right-click a row.
