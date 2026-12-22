---
sidebar_position: 18.9
title: Menu Bar and Menus
description: A menu bar with drop-down menus drawn by Pushrod, with separators, check and radio items, disabled items, submenus, shortcut text, and mnemonics.
---

# Menu Bar and Menus

`MenuBar`, `Menu`, and `MenuItem` (module `pushrod_widgets::menu`): a menu bar with drop-down menus. Pushrod draws them itself, so they look and behave the same on every platform. The operating system's menu bar and native menus are never used.

All three are ordinary widgets, and the bar and the menus are [composite widgets](../guides/composite-widgets.md): every title and every item is a part with its own ID, text, font, and color.

![The Menu Bar and Menus page of the showcase: a menu bar with File, Edit, and View, and the File menu open below its inverted title, showing shortcuts, separators, a dimmed Revert item, and a Recent item with a submenu arrow](/img/screenshots/showcase-page-menu-bar-and-menus.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: press a title, or its mnemonic
    Open --> Open: hover another title, Left or Right
    Open --> Submenu: hover a submenu item, or Right
    Submenu --> Open: Left or Escape
    Open --> Closed: choose an item (Triggered)
    Submenu --> Closed: choose an item (Triggered)
    Open --> Closed: Escape, or a press outside
```

## Creating it

```rust checked title="src/menus.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// The menus of a fictional text editor.  Returns the bar's ID.
pub fn build_menus(engine: &mut Engine) -> WidgetId {
    engine.add_widget(
        MenuBar::new()
            .size(640, 24)
            .menu(
                Menu::new("_File")
                    .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
                    .item(MenuItem::new("_Open...").shortcut_text("Ctrl+O"))
                    .separator()
                    .item(MenuItem::new("_Save").action_name("save"))
                    .item(MenuItem::new("_Revert").enabled(false))
                    .item(
                        MenuItem::new("Recen_t").submenu(
                            Menu::new("Recent")
                                .item(MenuItem::new("notes.txt"))
                                .item(MenuItem::new("report.txt")),
                        ),
                    )
                    .separator()
                    .item(MenuItem::new("_Quit").shortcut_text("Ctrl+Q")),
            )
            .menu(
                Menu::new("_View")
                    .item(MenuItem::new("_Word wrap").checkable(true))
                    .separator()
                    .item(MenuItem::new("_Small").radio(false))
                    .item(MenuItem::new("_Medium").radio(true))
                    .item(MenuItem::new("_Large").radio(false)),
            ),
    )
}
```

A `_` before a letter marks a [mnemonic](../concepts/keyboard-mnemonics.md): the letter is underlined. A title's mnemonic opens its menu (Alt+F); an item's mnemonic chooses the item while its menu is open.

### `MenuBar`

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `MenuBar::new()` | | | An empty bar: white, with a one-pixel black border. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `400, 24` | Width and height (`BAR_HEIGHT` is 24). |
| `menu(menu)` | `Menu` | none | Adds a menu at the right end, under the menu's title. |

### `Menu`

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Menu::new(title)` | `impl Into<String>` | required | The title shown in the bar. A submenu's title is not shown. |
| `item(item)` | `MenuItem` | none | Adds an item at the end. |
| `separator()` | | | Adds a separator at the end. |

A menu sizes itself to its items, and is hidden until it is opened.

### `MenuItem`

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `MenuItem::new(label)` | `impl Into<String>` | required | An ordinary item. |
| `MenuItem::separator()` | | | A line between groups of items. |
| `MenuItem::from_action(&action)` | `&Action` | | Copies an [action](../events/actions-and-keyboard-shortcuts.md)'s label, shortcut, check state, tooltip, and enabled state. |
| `shortcut_text(text)` | `impl Into<String>` | empty | Text shown at the right, such as `"Ctrl+S"`. It is only a label; the key itself belongs to an action. |
| `checkable(checked)` | `bool` | | Makes it a check item with a check mark. |
| `radio(checked)` | `bool` | | Makes it a radio item with a dot. The radio items directly above and below it form its group; a separator ends the group. |
| `submenu(menu)` | `Menu` | none | Makes it open another menu beside it, with an arrow at the right. |
| `enabled(bool)` | `bool` | `true` | A disabled item is dimmed and cannot be highlighted or chosen. |
| `action_name(name)` | `impl Into<String>` | the label, without its `_` | The name reported in `Triggered { action }`. |
| `font(font)` / `font_color(color)` | `Font` / `Color` | default font, black | The text of the label and the shortcut. |

## Methods

| Method | Does |
|---|---|
| `MenuBar::menus()` / `MenuBar::titles()` | The IDs of the menus and of their titles, left to right. `titles()[i]` opens `menus()[i]`. |
| `MenuBar::open_menu()` | The index of the open menu, or `None`. |
| `MenuBar::show_menu(cache, bar, index)` | Opens a menu from code, as a press on its title does. |
| `MenuBar::add_menu(cache, bar, menu)` / `MenuBar::remove_menu(cache, bar, index)` | Adds a menu at the right end, or removes one with its title and items. |
| `Menu::items()` | The IDs of the items, top to bottom, separators included. |
| `Menu::title()` | The title given to `Menu::new`. |
| `Menu::active_item()` | The highlighted item, or `None`. |
| `Menu::add_item(cache, menu, item)` / `Menu::insert_item(cache, menu, index, item)` | Adds an item at the end, or at a position. The menu grows to fit. |
| `Menu::add_separator(cache, menu)` | Adds a separator at the end. |
| `Menu::remove_item(cache, menu, index)` | Removes an item, and its submenu if it has one. |
| `MenuItem::get_text()` / `set_text(text)` | The label. |
| `MenuItem::get_shortcut_text()` / `set_shortcut_text(text)` | The shortcut text. |
| `MenuItem::get_font()` / `set_font(font)`, `get_font_color()` / `set_font_color(color)` | The text's font and color. The background is the item's color (`set_color`). |
| `MenuItem::is_checked()` / `set_checked(bool)` | The mark of a check or radio item. `set_checked` emits no event and does not change the other radio items. |
| `MenuItem::kind()` | `MenuItemKind::Normal`, `Check`, `Radio`, `Separator`, `Submenu`, or `Title`. |
| `MenuItem::submenu_id()` | The ID of the submenu the item opens. |
| `MenuItem::get_action_name()` | The name reported in `Triggered`. |
| `MenuItem::is_highlighted()` / `is_selectable()` | Whether it is drawn inverted; whether it can be chosen (not a separator, not disabled). |
| `menu::shortcut_label(&shortcut)` | Formats an action's `Shortcut` as menu text: `Ctrl+S`, `Ctrl+Shift+F5`. |

The functions that take `cache` change the parts of a bar or menu that is already in a window; pass `engine.widgets()` or, in a callback, `ui.widgets()`.

```rust checked title="src/recent_files.rs"
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuItem};

/// Adds a file to the top of a fictional "Recent" menu and renames the item below it.
pub fn remember(engine: &mut Engine, recent: WidgetId, path: &str) -> Result<WidgetId> {
    let item = Menu::insert_item(engine.widgets(), recent, 0, MenuItem::new(path))?;
    let items = engine
        .widgets()
        .get_as::<Menu>(recent)
        .map(Menu::items)
        .unwrap_or_default();

    // Every item is a part: retrieve it by ID and restyle it like any other widget.
    if let Some(older) = items
        .get(1)
        .and_then(|&id| engine.widgets().get_as_mut::<MenuItem>(id))
    {
        older.set_shortcut_text("earlier");
    }

    Ok(item)
}
```

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md). A menu chooses its own size and is shown and hidden by opening and closing it, so do not call `set_size` or `set_hidden` on a `Menu`.

## Parts

| Composite | Name | Type | Is |
|---|---|---|---|
| `MenuBar` | `"title:0"`, `"title:1"`, ... | `MenuItem` | The titles, left to right. A title is inverted while its menu is open. |
| `MenuBar` | `"menu:0"`, `"menu:1"`, ... | `Menu` | The menus, in the same order as the titles. |
| `Menu` | `"item:0"`, `"item:1"`, ... | `MenuItem` | The items, top to bottom, separators included. |
| `Menu` | `"submenu:0"`, ... | `Menu` | The submenus, in the order they were added; `MenuItem::submenu_id()` tells which item opens which. |

`MenuBar::typed_parts()` and `Menu::typed_parts()` return the same IDs as a `MenuBarParts` or `MenuParts` struct.

## Events and callbacks

Choosing an item closes every menu, then emits these for the item's ID:

| Event | Emitted when | Callback |
|---|---|---|
| `Event::Clicked { id, button, count }` | An ordinary item is chosen. | `engine.on_click(item, ..)` |
| `Event::Toggled { id, checked }` | A check item is flipped, or a radio item is selected (`checked` is `true`). | `engine.on_toggle(item, ..)` |
| `Event::Triggered { id, action }` | Any item is chosen, after the event above; `action` is the item's action name. | `engine.on_event(..)` |
| `Engine(MenuOpened { id, owner })` | A menu or submenu opened. `owner` is the bar, or the menu a submenu belongs to. | `engine.on_engine_event(..)` |
| `Engine(MenuClosed { id })` | A menu or submenu closed. | `engine.on_engine_event(..)` |

An item bound to an [action](../events/actions-and-keyboard-shortcuts.md) runs the action when it is chosen, and follows the action's label, enabled state, and checked state:

```rust checked title="src/save_menu.rs"
use pushrod::action::{Action, StandardShortcut};
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuItem};

/// Adds a Save item to a fictional File menu.  The item, its Ctrl+S (Cmd+S on macOS)
/// shortcut, and any button bound to the same action all run the one callback.
pub fn add_save(engine: &mut Engine<u32>, file_menu: WidgetId) -> Result<()> {
    let action = Action::new("_Save").standard_shortcut(StandardShortcut::Save);
    let item = MenuItem::from_action(&action);
    let save = engine.add_action(action);
    let item = Menu::add_item(engine.widgets(), file_menu, item)?;

    engine.bind_widget(save, item);
    engine.on_action(save, |saves, _ui| *saves += 1);

    Ok(())
}
```

## How it responds

**Mouse**

- **Pressing a title** opens its menu under it; pressing it again closes it.
- While a menu is open, **moving over another title** switches to that menu, and **moving over an item** highlights it. An item with a submenu opens the submenu beside it.
- **Releasing the mouse button over an item** chooses it. Both styles work: press the title, drag to the item, and release; or click the title, then click the item.
- **A press outside the menus** closes them. The press still reaches the widget under it, so one click both closes a menu and presses a button.

**Keyboard**

While a menu is open it receives every key; the keyboard focus does not move, and the rest of the window sees no keys until the menu closes.

| Key | Does |
|---|---|
| A title's mnemonic (Alt+F, or F when no text field has the focus) | Opens that menu with its first item highlighted. |
| Up, Down, Home, End | Move the highlight, skipping separators and disabled items, wrapping at the ends. |
| Right | Opens the highlighted item's submenu, or else the next menu. |
| Left | Closes a submenu, or else opens the previous menu. |
| Return, Space | Chooses the highlighted item. |
| An item's mnemonic | Chooses that item, or opens its submenu. |
| Escape | Closes the submenu or menu that is open. |

**Drawing**

- An open menu is drawn in the **overlay layer**: above every other widget in the window, wherever the bar is in the widget tree, and not clipped by the bar or its parents. See [Clip children to their parent's bounds](../concepts/clip-children-to-their-parent-s-bounds.md).
- The bar and the menus are white with a one-pixel black border. The highlighted item and the open menu's title are inverted. A disabled item is dimmed. All of it is drawn with `paint::fill`, `paint::border`, `paint::text`, and lines.

## Loading a menu from resources

A menu designed in Chassis's [menu editor](../chassis/projects-and-resources.md#menus) is a menu resource in the program's resource file. Load it at run time by its generated ID and build the widgets from it, instead of building them in code:

| Function | Builds |
|---|---|
| `menu_bar_from_resource(&menu)` | A `MenuBar` with one `Menu` per top-level submenu, titled with its label. A top-level command or separator has no menu to open, so it is left out. |
| `menu_from_resource(title, &menu)` | A `Menu` holding the top-level items: a context menu, or one menu on its own. |
| `menu_from_items(title, &items)` and `menu_item_from_resource(&item)` | A menu from a list of items, and one item (with its submenu). |
| `bind_menu_actions(&mut engine, bar_or_menu)` | Binds each item to the registered action its action name names (`Action::named`). A bound item takes the action's label, enabled state, and checked state. Returns the names no action has. |

Each command becomes a `MenuItem` with its label (a `_` marks the mnemonic), action name, shortcut text, and enabled state; a check item is `checkable`. A separator becomes a separator, and a submenu an item that opens it.

```rust checked title="src/menus.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::resource::{MenuId, Resources};
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{bind_menu_actions, menu_bar_from_resource};

/// Adds the main menu bar of a fictional notes program, loaded by ID, and binds its Save item.
/// Returns the bar's ID, or `None` if the resource file has no such menu.
pub fn load_main_menu(engine: &mut Engine, resources: &Resources, main: MenuId) -> Option<WidgetId> {
    let menu = resources.menu(main)?;

    engine.add_action(Action::new("Save").named("save"));

    let bar = engine.add_widget(menu_bar_from_resource(menu).size(640, 24));
    let unbound = bind_menu_actions(engine, bar);

    for name in unbound {
        eprintln!("No action named {name}");
    }

    Some(bar)
}
```

In a Chassis project the ID is a generated constant, such as `ids::menus::MAIN_MENU`.

## Notes

- **Order of events.** `MenuClosed` comes before the item's `Clicked` or `Toggled` and `Triggered`, so a callback that opens a dialog or another menu starts from a window with no menu open.
- **Shortcuts are actions.** `shortcut_text` only shows text. To make Ctrl+S work, give an action the shortcut and bind the item to it, as in the sample above.
- **Widths are estimated.** A menu is sized when its items change, outside of painting, from the number of characters and the font size. A label much wider than average is shortened with an ellipsis.
- **Changing a label.** After `MenuItem::set_text`, the menu (or the bar, for a title) takes its new width the next time it is arranged, which is when it next opens at the latest.
- **Modal dialogs.** Opening a [modal dialog](../forms/modal-dialogs.md) closes every open menu.

## Design credits

Inspired by: Menus on every desktop system; shared actions from Qt. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Menus that would open past the edge of the window are not moved back inside it yet.
- Icons on items arrive with the icon widget.

## See also

- [Context menus](context-menu.md) open a `Menu` at the pointer on a right click, a long press, or the Menu key.

## Try it

`cargo run -p pushrod-widgets --example menu` drives File and Edit menus headlessly, with the mouse and the keyboard, and prints the events. The Pushrod Showcase has a Menu Bar and Menus page: `cargo run -p pushrod-showcase`.
