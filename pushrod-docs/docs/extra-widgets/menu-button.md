---
sidebar_position: 4
title: Menu button and split button
description: "A button that opens a menu, and a split button whose label part runs a default action and whose arrow part opens a menu of the others."
---

# Menu button and split button

Some commands have variants (Save, Save As, Save a Copy) or a list of related actions, and a plain button can only run one of them. `pushrod_extra_widgets::menu_button` has two buttons for that:

- **`MenuButton`** (registered as `extra.menu_button`) shows a down arrow and opens its menu.
- **`SplitButton`** (registered as `extra.split_button`) has two parts divided by a line: the label part runs a default command, and the arrow part opens the menu.

Each is a [composite widget](../guides/composite-widgets.md) whose one part is a standard [menu](../widgets/menu-bar-and-menus.md). Both are drawn flat: a white face, a one-pixel black border, inverted when pressed or open.

![Four steps: a Sort by button with a down arrow; its menu open below it with Name, Date, Size, and Descending, the button inverted; a Save split button with its label part pressed; its arrow part inverted and a menu with Save, Save As, and Save a Copy and their shortcuts](/img/screenshots/menu-button.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: press, Space, Return, or Alt+Down (MenuOpened)
    Open --> Closed: choose an item (the item's action)
    Open --> Closed: Escape, press the button or outside
```

## Creating them

```rust checked title="src/save_buttons.rs"
use pushrod::action::{Action, StandardShortcut};
use pushrod::engine::Engine;
use pushrod_extra_widgets::menu_button::{MenuButton, MenuButtonCallbacks, SplitButton};
use pushrod_widgets::menu::{Menu, MenuItem, bind_menu_actions};

/// Adds a "Sort by" menu button and a "Save" split button.
///
/// # Arguments
///
/// * `engine` - The engine to add the widgets to.
pub fn build(engine: &mut Engine<u32>) {
    let save = engine.add_action(
        Action::new("Save")
            .named("save")
            .standard_shortcut(StandardShortcut::Save),
    );
    let save_as = engine.add_action(Action::new("Save As…").named("save_as"));
    engine.on_action(save, |saves, _ui| *saves += 1);
    engine.on_action(save_as, |saves, _ui| *saves += 1);

    let sort = engine.add_widget(
        MenuButton::new(
            "Sort by",
            Menu::new("")
                .item(MenuItem::new("Name"))
                .item(MenuItem::new("Date")),
        )
        .at(20, 20),
    );
    engine.on_menu_open(sort, |_saves, _ui, _id| {});

    // Menu items made from actions, then bound to them by name.
    let menu = [save, save_as]
        .into_iter()
        .filter_map(|id| engine.actions().get(id))
        .map(|action| {
            MenuItem::from_action(action).action_name(action.name.clone().unwrap_or_default())
        })
        .fold(Menu::new(""), Menu::item);
    let button = engine.add_widget(SplitButton::new("Save", menu).at(200, 20));
    let menu = engine
        .widgets()
        .get_as::<SplitButton>(button)
        .and_then(SplitButton::menu);

    if let Some(menu) = menu {
        bind_menu_actions(engine, menu);
    }

    // The label part runs Save.
    engine.bind_widget(save, button);
}
```

| Method | What it does |
|---|---|
| `MenuButton::new(label, menu)` | A menu button, 86 × 26. A `_` before a letter of the label marks its mnemonic. |
| `SplitButton::new(label, menu)` | A split button, 73 × 26; the arrow part is 23 pixels of it. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |
| `menu()` | The menu part's ID, to add, remove, and bind items. `None` before the button is added. |
| `get_text()`, `set_text(text)` | Reads or changes the label. Also the `text` property. |
| `is_open()` | `true` while the menu is open. |

In a form file, `extra.menu_button` and `extra.split_button` take the common properties and `text`. Their menus start empty; add items with `Menu::add_item`.

## Menu items as actions

Menu items are ordinary [menu items](../widgets/menu-bar-and-menus.md). `MenuItem::from_action` copies an action's label, shortcut text, and enabled state, and binding the item (`Engine::bind_widget`, or `bind_menu_actions` for a whole menu) keeps the label and enabled state in step and runs the action when the item is chosen. A disabled item cannot be chosen.

Bind a `SplitButton` itself to an action to make that the command its label part runs. The button then takes the action's label and enabled state, so a disabled default action disables the whole button, its arrow part included.

## Mouse and keyboard

| Input | `MenuButton` | `SplitButton` |
|---|---|---|
| Press the button | Opens or closes the menu | Arrow part: opens or closes the menu |
| Click the label part | | Runs the default command (`Clicked`) |
| Space or Return | Opens the menu | Runs the default command |
| Alt+Down | Opens the menu | Opens the menu |
| The label's mnemonic | Opens the menu | Runs the default command |

While the menu is open, the arrow keys move the highlight, Return chooses, and Escape closes it. Choose with the mouse by clicking an item. The menu opens below the button, or above it when the window has no room below.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Clicked { id }` | Split button's label part clicked | `on_click(id, \|state, ui\| ..)` |
| `MenuOpened { id }` | Menu shown | `on_menu_open(id, \|state, ui, id\| ..)` |
| (action) | Menu item chosen | the action's own callback |

`MenuOpened` is a [custom event](../events/custom-events.md) carrying the button's ID; `on_menu_open` comes from the `MenuButtonCallbacks` trait, implemented for `Engine`. The menu also emits the engine events `MenuOpened` and `MenuClosed` with the menu's own ID.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Menu Button**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QToolButton menu modes, GTK GtkMenuButton and libadwaita's split button, macOS pull-down buttons and NSComboButton, Win32 split buttons, the Mac OS 8 bevel button with a pop-up arrow. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
