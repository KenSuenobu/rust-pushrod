---
sidebar_position: 11.5
title: Choice Button
description: Pick one of several options compactly, from a pop-up list or by clicking to cycle through them.
---

# Choice Button

`ChoiceButton` (module `pushrod_widgets::choice_button`): picks one of several options without the room a column of [radio buttons](radio-button.md) takes. It shows the selected option in a framed box and works in one of two modes:

- **Popup** (the default): pressing the button opens a list of every option over it, placed so the selected option sits under the pointer. A down arrow at the right marks it.
- **Cycle**: each click shows the next option, and Shift-click the previous one, with no list. A small circle at the left marks it. It is the most compact choice for two to five options.

The button is a [composite widget](../guides/composite-widgets.md): the pop-up list is a [Menu](menu-bar-and-menus.md) part, and each option is a `MenuItem` row in it, so every option can be retrieved and restyled.

![The Choice Button page of the showcase: a Size pop-up button showing Medium with a down arrow, an Align cycle button showing Left after a circle, and a grayed-out disabled pop-up button showing Automatic](/img/screenshots/showcase-page-choice-button.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: press, Space, Up, or Down (Popup)
    Open --> Closed: choose an option (SelectionChanged)
    Open --> Closed: Escape, or a press outside
    Closed --> Closed: click or Space (Cycle, SelectionChanged)
```

## Creating it

```rust checked title="src/choices.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode};

/// The size and alignment choices of a fictional label editor.  Returns both IDs.
pub fn build_choices(engine: &mut Engine) -> (WidgetId, WidgetId) {
    let size = engine.add_widget(
        ChoiceButton::new(["Small", "Medium", "Large"])
            .select(1)
            .at(60, 14)
            .size(140, 24),
    );
    let align = engine.add_widget(
        ChoiceButton::new(["Left", "Center", "Right"])
            .mode(ChoiceMode::Cycle)
            .at(60, 50)
            .size(110, 24),
    );

    engine.on_selection_change(size, move |_state, ui| {
        let chosen = ui
            .widgets()
            .get_as::<ChoiceButton>(size)
            .and_then(ChoiceButton::selected_text);

        println!("size: {chosen:?}");
    });

    (size, align)
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `ChoiceButton::new(items)` | any list of strings | required | The options, top to bottom. A `_` before a letter marks the option's mnemonic in the list; the button shows the text without it. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `140, 24` | Width and height in pixels. The list is at least as wide as the button. |
| `mode(mode)` | `ChoiceMode` | `Popup` | `ChoiceMode::Popup` or `ChoiceMode::Cycle`. |
| `select(index)` | `usize` | `0` | The option selected at the start. An index past the last option selects nothing. |
| `font(font)` | `Font` | default font | The font of the button's text. |
| `font_color(color)` | `Color` | black | The color of the button's text and its arrow or circle. |

## Methods

| Method | Does |
|---|---|
| `selected()` | The selected option's index, or `None` when there are no options. |
| `set_selected(index)` | Selects an option (`None` for none); emits `SelectionChanged` on the next frame if the selection changed. |
| `selected_text()` | The selected option's text, without a mnemonic marker. |
| `texts()` | Every option's text, top to bottom. |
| `items()` | The rows' IDs (`MenuItem`s), top to bottom. |
| `list()` | The pop-up list's ID (a `Menu`). |
| `get_mode()` / `set_mode(mode)` | How the button lets the user choose. Switching to cycle mode closes the list. |
| `is_open()` | Whether the list is open. |
| `is_pressed()` | Whether the button is drawn pressed (cycle mode, while held). |
| `get_font()` / `set_font(font)`, `get_font_color()` / `set_font_color(color)` | The button's own text style. |
| `ChoiceButton::add_item(cache, choice, text)` | Adds an option at the end; returns its row's ID. A button with no options selects it. |
| `ChoiceButton::insert_item(cache, choice, index, text)` | Inserts an option; an index past the end appends. The selection stays on the same option. |
| `ChoiceButton::remove_item(cache, choice, index)` | Removes an option; returns its row's ID. Removing the selected option selects the one in its place (or the new last one) and emits `SelectionChanged`. |
| `ChoiceButton::set_item_text(cache, choice, index, text)` | Changes an option's text, in the list and on the button. |
| `ChoiceButton::show_list(cache, choice)` | Opens the list from code, as a press does (popup mode only). Close it with `WidgetCache::close_popups`. |
| `typed_parts()` | The `ChoiceButtonParts { list, items }`. |

The functions that take a `cache` return an `Error` if `choice` does not exist, is not a choice button, or (for `remove_item` and `set_item_text`) has no option at `index`.

The button also has two [properties](../forms/property-introspection.md): `selected` (the index, `-1` for none) and `mode` (`popup` or `cycle`).

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Mouse and keyboard

In popup mode, pressing the button opens the list with the selected option highlighted. Either drag to an option and release, or click the button and then click an option. A press outside the list, or Escape, closes it without a change. In cycle mode, a click selects the next option (after the last comes the first) and a Shift-click the previous one; the button is drawn inverted while the mouse button is held down on it.

| Mode | Key | What it does |
|---|---|---|
| Popup | Space, Up, Down | Opens the list with the selected option highlighted |
| Popup, list open | Up, Down, Home, End | Move the highlight |
| Popup, list open | Return, Space | Choose the highlighted option |
| Popup, list open | An option's mnemonic | Choose that option |
| Popup, list open | Escape | Close the list without a change |
| Cycle | Space, Down, Right | Select the next option |
| Cycle | Shift+Space, Up, Left | Select the previous option |

Right to left, the button is mirrored (the arrow or circle and the text swap sides), Left and Right swap in cycle mode, and the list lines up with the button's right edge.

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `SelectionChanged { id }` | The selected option changes, whether the user, `set_selected`, or removing the selected option changed it; read `selected()` | `on_selection_change(id, ..)` |
| `EngineEvent::MenuOpened` / `MenuClosed` | The list opens or closes | `on_event` |

Choosing an option also emits the row's own `Clicked` and `Triggered`, as any menu item does. Choosing the option that was already selected closes the list without a `SelectionChanged`. Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

`ChoiceButton` is a composite:

| Part | Type | Holds |
|---|---|---|
| `list` | `Menu` | The pop-up list; hidden until it opens, and drawn above every other widget. |
| `item:0`, `item:1`, ... (parts of `list`) | `MenuItem` | One row per option, top to bottom. |

Every row is a normal `MenuItem`, so its font and colors can be changed through the cache. Change its text with `ChoiceButton::set_item_text`, so the button shows the new text too:

```rust checked title="src/restyle_choice.rs"
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::menu::MenuItem;

/// Renames the second size of a fictional label editor and marks the third in red.
pub fn restyle(cache: &mut WidgetCache, choice: WidgetId) -> Result<()> {
    ChoiceButton::set_item_text(cache, choice, 1, "Regular")?;

    let third = cache
        .get_as::<ChoiceButton>(choice)
        .and_then(|button| button.items().get(2).copied());

    if let Some(row) = third.and_then(|id| cache.get_as_mut::<MenuItem>(id)) {
        row.set_font_color(Color::RGB(200, 0, 0));
        row.set_color(Color::WHITE);
    }

    Ok(())
}
```

## Notes

- Drawn as in the design mockup: a white box with a one-pixel black border and a light gray inner frame, the text 8 pixels in (28 in cycle mode, after a 12-pixel circle), and a 9-pixel down arrow 18 pixels from the right edge in popup mode. The list is drawn like a [menu](menu-bar-and-menus.md), with the highlighted row inverted.
- The list opens with the selected row's middle on the button's middle, so it is under the pointer, then moves as little as it must to stay inside the window.
- A click on the button (a press and a release in the same place) leaves the list open, so the user can then click an option. A release more than 4 pixels from the press chooses the option under it.
- In cycle mode the list is never shown, but its rows are still the options, so `items()`, `add_item`, and `remove_item` work the same way.
- The button is not in the [widget registry](registry.md): its options are given in code.

## Design credits

Inspired by: Pop-up buttons on NeXTSTEP and the Mac; option menus in Motif; cycle gadgets on AmigaOS; combo boxes in Qt and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Nothing yet.
