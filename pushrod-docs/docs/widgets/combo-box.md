---
sidebar_position: 15.7
title: Combo Box
description: A text field with a drop-down list of suggestions that typing filters.
---

# Combo Box

`ComboBox` (module `pushrod_widgets::combo_box`): a text field with a drop-down list of suggestions. Use it when a few values are common but any text is allowed, such as a font name or a point size. To pick only from fixed options, use a [choice button](choice-button.md).

- **Typing** filters the list to the items that start with the text, ignoring case.
- **The arrow button** opens the list with every item.
- **Choosing** an item fills the field and closes the list.

The combo box is a [composite widget](../guides/composite-widgets.md) of a [text field](text-field.md), a [glyph button](glyph-button.md), and a [list view](list-view.md), and each part can be retrieved and restyled.

![Three Font combo boxes: one showing Helvetica, one with "Co" typed and an open list of Courier (highlighted) and Courier New, and one showing the chosen Courier](/img/screenshots/combo-box.png)

![The Combo Box page of the showcase: a Font combo box showing Helvetica, a narrow Size combo box showing 12, and a grayed-out disabled combo box showing Automatic](/img/screenshots/showcase-page-combo-box.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: type with a match (TextChanged)
    Closed --> Open: arrow button, Up, or Down
    Open --> Open: type (TextChanged), or move the highlight
    Open --> Closed: choose an item (SelectionChanged)
    Open --> Closed: Escape, Tab, arrow button, a press outside, or no match
```

## Creating it

```rust checked title="src/font_choice.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::combo_box::ComboBox;

/// The font choice of a fictional label editor.  Returns its ID.
pub fn build_font_choice(engine: &mut Engine) -> WidgetId {
    let font = engine.add_widget(
        ComboBox::new(["Courier", "Courier New", "Geneva", "Helvetica"])
            .with_text("Helvetica")
            .at(60, 14)
            .size(180, 26),
    );

    engine.on_text_change(font, move |_state, ui| {
        if let Some(combo) = ui.widgets().get_as::<ComboBox>(font) {
            println!("typed: {}", combo.text());
        }
    });
    engine.on_selection_change(font, move |_state, ui| {
        if let Some(combo) = ui.widgets().get_as::<ComboBox>(font) {
            println!("chosen: {} (item {:?})", combo.text(), combo.selected());
        }
    });

    font
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `ComboBox::new(items)` | any list of strings | required | The suggestions, top to bottom. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `180, 26` | Width and height in pixels, with the arrow button and two pixels on each side for the field's focus ring. |
| `with_text(text)` | `&str` | empty | The text to start with; it need not be one of the items. |
| `max_visible_rows(rows)` | `usize` | `8` | The most rows the open list shows before it scrolls. |

## Methods

| Method | Does |
|---|---|
| `text()` | The text in the field. |
| `set_text(text)` | Replaces the text. Emits nothing, and the list does not open. |
| `selected()` | The index of the first item equal to the text, or `None` for any other text. |
| `items()` | Every item, whether or not the list shows it now. |
| `add_item(text)` | Adds an item at the end. |
| `remove_item(index)` | Removes an item and returns its text, or `None` if there is no such item. The field keeps its text. |
| `is_open()` | Whether the list is open. |
| `show_list()` | Opens the list with every item before the next frame, and gives the field the focus. Close it with `WidgetCache::close_popups`. |
| `typed_parts()` | The `ComboBoxParts { field, button, list }`. |

An open list is updated when items are added or removed. The combo box also has a `text` [property](../forms/property-introspection.md).

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Mouse and keyboard

A click on the arrow button opens the list, or closes it. A click on an item chooses it. A press outside closes the list and keeps the text.

The field has the keyboard focus the whole time, so its [editing keys](text-field.md) work while the list is open. The list uses these keys:

| List | Key | What it does |
|---|---|---|
| Closed | Up, Down | Opens the list with every item |
| Open | Up, Down, Page Up, Page Down | Move the highlight |
| Open | Return | Chooses the highlighted item |
| Open | Escape | Closes the list and keeps the text |
| Open | Tab | Moves the focus on, closes the list, and keeps the text |

The item equal to the text is highlighted, or else the first match, so typing "Co" and pressing Return chooses Courier. To keep "Co" itself, press Escape or Tab instead.

Right to left, the arrow button is at the left.

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `TextChanged { id }` | The user edits the text; read `text()` | `on_text_change(id, ..)` |
| `SelectionChanged { id }` | The user chooses an item from the list, even the one already shown; read `text()` or `selected()` | `on_selection_change(id, ..)` |
| `EngineEvent::MenuOpened` / `MenuClosed` | The list opens or closes | `on_event` |

Choosing an item emits only `SelectionChanged`, not `TextChanged`. Changes from code emit neither. The parts emit their own events under their own IDs, such as the field's `EditingFinished`. Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

| Part | Type | Holds |
|---|---|---|
| `field` | `TextField` | The text. |
| `button` | `GlyphButton` | The arrow. |
| `list` | `ListView` | The drop-down list; hidden until it opens, and drawn above every other widget. |

```rust checked title="src/restyle_combo.rs"
use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::combo_box::ComboBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::list_view::ListView;

/// Adds a font, draws the text and the arrow in blue, and makes the list's rows taller.
pub fn restyle(cache: &mut WidgetCache, combo: WidgetId) {
    let blue = Color::RGB(0, 0, 160);
    let Some(widget) = cache.get_as_mut::<ComboBox>(combo) else {
        return;
    };

    widget.add_item("Times");

    let parts = widget.typed_parts();

    if let Some(field) = cache.get_mut(parts.field) {
        field.set_style(
            VisualState::empty(),
            StateStyle::default().with_foreground(blue),
        );
    }
    if let Some(button) = cache.get_as_mut::<GlyphButton>(parts.button) {
        button.set_font_color(blue);
    }
    if let Some(list) = cache.get_as_mut::<ListView>(parts.list) {
        list.set_row_height(24);
    }
}
```

Change the items and the text through the combo box, not its parts: it fills the list itself.

## Notes

- The list is as wide as the combo box and opens below it, or above when only that side has the room.
- The list is a [passive pop-up](../guides/keyboard-and-focus.md#menus-and-pop-ups): it floats above the other widgets and leaves the keys with the field.
- The combo box is not in the [widget registry](registry.md): its items are given in code.

## Design credits

Inspired by: Combo boxes in Motif, Windows, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Nothing yet.
