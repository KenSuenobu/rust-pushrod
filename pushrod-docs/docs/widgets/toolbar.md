---
sidebar_position: 18.95
title: Toolbar
description: A row of tool buttons made from actions, with toggles, disabled states, tooltips, and a >> menu for the buttons that do not fit.
---

# Toolbar

`Toolbar` (module `pushrod_widgets::toolbar`): a row of tool buttons, one for each [action](../events/actions-and-keyboard-shortcuts.md), so the commands used most often are one click away. A button shows the action's icon, its text, or both. A checkable action's button stays pressed while the action is checked, a disabled action's button is grayed out, and the button's tooltip is the action's tooltip. When the toolbar is too narrow for every button, the ones that do not fit move into a `>>` menu.

The toolbar is a [composite widget](../guides/composite-widgets.md), and every tool button is an [Image Button](image-button.md) part, so each one can be retrieved and restyled.

![The Toolbar page of the showcase: a toolbar of New, Open, Save, B (pressed), I, and Paste (grayed out) with gray separators between the groups; a toolbar of three icons; and a narrow toolbar with New, Open, Save, and a >> button](/img/screenshots/showcase-page-toolbar.png)

```mermaid
stateDiagram-v2
    [*] --> AllShown
    AllShown --> Overflowing: the toolbar becomes too narrow
    Overflowing --> AllShown: the toolbar becomes wide enough
    Overflowing --> MenuOpen: press >>
    MenuOpen --> Overflowing: press >> again, or press outside
    MenuOpen --> Overflowing: choose an item (Triggered)
```

## Creating it

```rust checked title="src/toolbar.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};

/// The toolbar of a fictional text editor.  Returns the toolbar's ID.
pub fn build_toolbar(engine: &mut Engine) -> WidgetId {
    let new = engine.add_action(Action::new("New").icon("assets/new.png").tooltip("New document"));
    let bold = engine.add_action(Action::new("Bold").icon("assets/bold.png").checkable(false));
    let paste = engine.add_action(Action::new("Paste").icon("assets/paste.png").enabled(false));

    let mut toolbar = Toolbar::new().size(640, 36).button_style(ToolButtonStyle::Auto);

    for id in [new, bold, paste] {
        if let Some(action) = engine.action(id) {
            toolbar = toolbar.action(action);
        }
    }

    let bar = engine.add_widget(toolbar);

    // Keep each button in step with its action, and let a click trigger it.
    let pairs = engine
        .widgets()
        .get_as::<Toolbar>(bar)
        .map(Toolbar::bindings)
        .unwrap_or_default();

    for (action, button) in pairs {
        engine.bind_widget(action, button);
    }

    engine.on_action(new, |_state, _ui| println!("new document"));

    bar
}
```

A button starts with the action's icon, label, tooltip, enabled and checked state. `Engine::bind_widget` keeps it in step from then on: change the action with `set_action_enabled`, `set_action_checked`, or `set_action_label` and the button follows, along with every menu item bound to the same action. Clicking a bound button triggers the action, so `on_action` runs.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Toolbar::new()` | none | required | An empty toolbar, 400 pixels wide and 36 high. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `400, 36` | Width and height in pixels. Buttons are 5 pixels in from the top and bottom, 6 from the left, and 6 apart. |
| `action(&action)` | `&Action` | none | Adds a tool button for the action at the end. |
| `separator()` | none | none | Draws a gray line before the next action added, to group the buttons. |
| `button_style(style)` | `ToolButtonStyle` | `Auto` | What the buttons show (below). |

`ToolButtonStyle`:

| Style | Shows |
|---|---|
| `Auto` | The icon when the action has one, otherwise its text. |
| `IconOnly` | The icon; the text if the action has no icon. |
| `TextOnly` | The text only. |
| `IconAndText` | The icon beside the text; the text if the action has no icon. |
| `TextAndIcon` | The text, then the icon to its right (`Run ▶`); the text if the action has no icon. |

## Methods

| Method | Does |
|---|---|
| `items()` | The tool buttons' IDs, left to right. |
| `bindings()` | Each button with its `ActionId`, for `Engine::bind_widget`. |
| `action_of(button)` | The action behind a button. |
| `get_button_style()` / `set_button_style(style)` | What the buttons show; the buttons follow on the next frame. |
| `shown_count()` / `is_overflowing()` | How many buttons are in the bar, and whether the `>>` button is showing. |
| `Toolbar::add_action(cache, bar, &action)` | Adds a button at the end; returns its ID. |
| `Toolbar::insert_action(cache, bar, index, &action)` | Inserts a button; an index past the end appends. |
| `Toolbar::remove_item(cache, bar, index)` | Removes a button; returns its ID. |
| `Toolbar::set_separator(cache, bar, index, on)` | Adds or removes the separator before a button. |
| `typed_parts()` | The `ToolbarParts { items, overflow, overflow_menu }`. |

The functions that take a `cache` return an `Error` if `bar` does not exist, is not a toolbar, or (for `remove_item`) has no button at `index`.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Clicked { id, .. }` | A tool button for a plain action is clicked | `on_click(button, ..)` |
| `Toggled { id, checked }` | A tool button for a checkable action is clicked | `on_toggle(button, ..)` |
| `Triggered { id, action }` | After either of the above; `action` is the action's label without its mnemonic marker | `on_action(action, ..)` for a bound action |

Choosing an item from the `>>` menu emits the same events for the button it stands for. A disabled button emits nothing. Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

`Toolbar` is a composite:

| Part | Type | Holds |
|---|---|---|
| `item:0`, `item:1`, ... | `ImageButton` | The tool buttons, left to right. |
| `overflow` | `ImageButton` | The `>>` button; hidden unless some buttons do not fit. |
| `overflow_menu` | pop-up | The buttons that do not fit, as rows; hidden until `>>` is pressed. |

Every tool button is a normal `ImageButton`, so its text, font, and colors can be changed through the cache:

```rust checked title="src/restyle.rs"
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::toolbar::Toolbar;

/// Renames the first tool button of a fictional editor's toolbar.
pub fn rename_first(cache: &mut WidgetCache, bar: WidgetId) {
    let first = cache.get_as::<Toolbar>(bar).and_then(|t| t.items().first().copied());

    if let Some(button) = first.and_then(|id| cache.get_as_mut::<ImageButton>(id)) {
        button.set_text("Create".to_string());
        button.set_color(Color::WHITE);
    }
}
```

An action's own label overwrites the button's text again the next time the action changes.

## Notes

- Drawn as in the design mockup: a white bar with a one-pixel border, 26-pixel buttons, 6 pixels between them, and a separator as a gray line 8 pixels wide in all. A text button is as wide as its label plus 18 pixels; an icon-only button is square.
- A button's width is estimated from its label (about nine pixels per character at the default font size) plus an assumed 16 by 16 icon; the toolbar decides again each time it is resized, or buttons are added or removed.
- The `>>` button takes room only when some buttons do not fit. A button is never split: the buttons that fit stay in order from the left, and every other button is in the menu.
- Pressing `>>` while the menu is open closes it, as does a press outside it. Making the toolbar wide enough for every button closes it too.
- A button that was hidden by the overflow is still a part: `items()` lists it and you can still change it.
- Actions are bound to the buttons with `Engine::bind_widget`; a toolbar that is not bound still draws the action's state as of when the button was made.

## Design credits

Inspired by: Toolbars in Windows, the Mac, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Vertical toolbars.
