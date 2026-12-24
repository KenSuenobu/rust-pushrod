---
sidebar_position: 8
title: Property grid
description: "A name and value inspector: collapsible categories, a draggable divider, typed editors in place, changed-from-default values in bold, and edits reported with old and new values."
---

# Property grid

`PropertyGrid` (module `pushrod_extra_widgets::property_grid`, registered as `extra.property_grid`) is a name and value inspector, like the inspector in Chassis or the settings page of an editor. It shows two columns, names on the left and values on the right, grouped under collapsible category header rows such as Identity, Appearance, Layout, and Behavior. Click a value to edit it in place; every committed edit is applied at once and reported with its old and new values, so your application can record it for undo.

It is drawn flat: gray category headers with a ▼ or ▶, light lines between rows and columns, the selected name inverted, values changed from their defaults in **bold**, and a one-pixel black border. Its editors are the standard [text field](../widgets) and [menus](../widgets/menu-bar-and-menus.md).

![Four panels: categories with the changed Text value in bold; Text clicked, editing "Save all" in place; Return commits it, emitting PropertyChanged(Text, old, new); and the divider dragged to the right](/img/screenshots/property-grid.png)

```text
  PropertyGrid (composite)
   ├── "editor"   TextField   shown over a value while it is typed
   └── "menu"     Menu        an enumeration's choices
```

```mermaid
stateDiagram-v2
    [*] --> Browsing
    Browsing --> Editing: text value clicked, Return, or F2
    Editing --> Browsing: Return or a click elsewhere (PropertyChanged)
    Editing --> Editing: Return on text that is not valid (marked)
    Editing --> Browsing: Escape
    Browsing --> Dragging: drag value pressed and moved
    Dragging --> Browsing: release (PropertyChanged)
    Browsing --> Choosing: enumeration clicked
    Choosing --> Browsing: choice made (PropertyChanged)
    Choosing --> Browsing: Escape, or a press outside
    Browsing --> Browsing: check box clicked, or Delete (PropertyChanged)
```

## Sources

A grid shows the properties of a **source**, any type implementing `PropertySource`:

| Source | What it shows |
|---|---|
| `PropertyList::new(properties)` | Properties your application holds: settings, a document's fields, anything. Edits change the list. |
| `WidgetProperties::new(widget_id)` | Any widget's properties, read and changed through Pushrod's [property introspection](../forms/property-introspection.md), with no code of your own. Its name comes first, under Identity. |
| Your own type | Implement `properties(&self, cache)` and `set_property(&mut self, cache, name, value)`. |

```mermaid
flowchart LR
    Grid["PropertyGrid"] -->|"properties(cache)"| Source["PropertySource"]
    Grid -->|"set_property(cache, name, value)"| Source
    Source --- List["PropertyList<br/>(the application's data)"]
    Source --- Widget["WidgetProperties<br/>(Widget::properties, set_property)"]
    Grid -->|"PropertyChanged { id, name, old, new }"| App["Application<br/>(undo, saving)"]
```

## Creating it

```rust checked title="src/inspector.rs"
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{
    GridProperty, PropertyChanged, PropertyEditor, PropertyGrid, PropertyGridCallbacks,
    PropertyList, WidgetProperties,
};
use pushrod_widgets::button::Button;

/// The changes made so far, newest last, for undo.
#[derive(Debug, Default)]
pub struct History {
    /// Each change, with its old and new values.
    pub changes: Vec<PropertyChanged>,
}

/// Adds a grid of a button's settings, and a grid inspecting a real button.
///
/// # Arguments
///
/// * `engine` - The engine to add the widgets to.
///
/// # Returns
///
/// The two grids' IDs.
pub fn build(engine: &mut Engine<History>) -> (WidgetId, WidgetId) {
    let settings = PropertyList::new([
        GridProperty::new("Identity", "Name", PropertyValue::Text("SaveButton".into())),
        GridProperty::new("Appearance", "Text", PropertyValue::Text("Save".into()))
            .default_value(PropertyValue::Text("Button".into())),
        GridProperty::new(
            "Appearance",
            "Background",
            PropertyValue::Color(Color::RGBA(50, 80, 160, 255)),
        ),
        GridProperty::new("Appearance", "Align", PropertyValue::Text("Center".into()))
            .editor(PropertyEditor::choice(["Left", "Center", "Right"])),
        GridProperty::new("Behavior", "Default", PropertyValue::Bool(true))
            .default_value(PropertyValue::Bool(false)),
        GridProperty::new("Behavior", "Tab order", PropertyValue::Int(1))
            .editor(PropertyEditor::Integer { min: 0, max: 99 }),
    ]);
    let grid = engine.add_widget(PropertyGrid::new(settings).at(10, 10).size(266, 200));

    // A real button, inspected through property introspection.  Values differing from a fresh
    // button's are drawn in bold.
    let button = engine.add_widget(Button::new("OK").at(300, 220).size(80, 26));
    let source = WidgetProperties::new(button).defaults_from(&Button::new("OK"));
    let inspector = engine.add_widget(PropertyGrid::new(source).at(300, 10).size(266, 200));

    for id in [grid, inspector] {
        engine.on_property_change(id, |history, _ui, _id, change| {
            history.changes.push(change.clone());
        });
    }

    (grid, inspector)
}
```

| Builder | What it sets | Default |
|---|---|---|
| `PropertyGrid::new(source)` | Where the properties come from. They are listed when the grid is added to a window. | (required) |
| `.divider(width)` | The width of the name column; both columns stay at least 40 pixels wide. | 110 |
| `.with_editor(kind, editor)` | A custom editor for `PropertyEditor::Custom(kind)` values. | none |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. Rows are 20 pixels tall; the rest scrolls. | 266 × 240 |

`GridProperty::new(category, name, value)` makes a row with the editor that suits the value, no default, and editable. Chain `.editor(..)`, `.default_value(..)`, and `.read_only(true)` to change that.

In a form file, `extra.property_grid` takes the common properties and `divider` (int, default 110). It starts with an empty `PropertyList`; give it a source from code with `set_source`.

## Editors

| `PropertyEditor` | Shown as | Edited by |
|---|---|---|
| `Text` | The text | Typing in place |
| `Integer { min, max }` | The number | Typing; values outside the range are clamped into it |
| `Drag { min, max }` | The number; inverted while dragged | Dragging sideways (one per pixel, a tenth with Shift, ten with Ctrl), or a click and typing a number or arithmetic such as `12*4+2`, as the [drag value](drag-value.md) does. Clamped into the range |
| `Float` | The number | Typing |
| `Bool` | A check box | A click, or Space |
| `Choice(names)` | The name and a ▼ | A pop-up list. A text value holds the name; a whole-number value holds the position in the list |
| `Color` | A swatch and `#RRGGBB` (`#RRGGBBAA` when not opaque) | Typing hex |
| `Font` | The font's text, such as `Open Sans 13` | Typing |
| `Custom(kind)` | What the registered `CustomEditor`'s `format` gives | Typing, read back by its `parse` |
| `Picker` | The text and `...` | Your own picker: a click or Return posts `PropertyPickRequested`; apply the choice with `set_value` |

Typed text that is not a valid value (`many` for a number, `blue` for a color) is not applied: the value stays as it was, and the row is **marked** with a red bar at its left and its name in red (`INVALID_COLOR`) until it is edited again. After **Return** the text field stays open on the text so it can be corrected; **Escape** gives up and clears the mark. A value the source refuses is marked the same way. `invalid()` names the marked property.

A drag value posts one `PropertyChanged`, on release, so a drag is one undo step. For `WidgetProperties`, `align_horizontal` and `align_vertical` are choices of `start`, `center`, `end`, and `fill`, positions and sizes are whole numbers in the core's ranges, and a property named `font` is a font. Change any of that with `WidgetProperties::editor(name, editor)` and `WidgetProperties::category(name, category)`.

A row can stand for several values that differ, such as one property of several selected objects: build it with `GridProperty::new(...).mixed(true)`. Its value is drawn blank (a check box empty, a color with no swatch), never in bold, and any value committed to it is applied and posts `PropertyChanged`, even the one the row holds, so a single edit sets them all. A click on a mixed check box checks it. Delete resets a mixed row that has a default. A `PropertyList` clears the mark once a value is set.

Rows can have a **bind button**, for an application that lets a property follow another: `set_bindable(names)` gives the named rows a small link mark at the right of their name, in gray (`UNLINKED_COLOR`), `BIND_BUTTON` pixels wide; clicking it selects the row and posts `PropertyBindRequested`, and edits nothing. `set_linked(names)` marks the named rows as bound: their link mark is drawn in ink, also on a row with no bind button. Both replace the names given before. Chassis uses them for [property bindings](../chassis/inspector.md#binding-a-property).

A custom editor is any type implementing `CustomEditor`:

```rust checked title="src/percent.rs"
use pushrod::registry::PropertyValue;
use pushrod_extra_widgets::property_grid::CustomEditor;

/// A fraction shown and typed as a percentage: `0.5` is `50%`.
#[derive(Debug)]
pub struct Percent;

impl CustomEditor for Percent {
    /// Formats a fraction as a whole percentage.
    ///
    /// # Arguments
    ///
    /// * `value` - The fraction.
    ///
    /// # Returns
    ///
    /// The percentage, such as `50%`.
    fn format(&self, value: &PropertyValue) -> String {
        match value {
            PropertyValue::Float(f) => format!("{}%", (f * 100.0).round()),
            other => format!("{other:?}"),
        }
    }

    /// Reads a percentage, with or without the `%`.
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    /// * `_current` - Not used.
    ///
    /// # Returns
    ///
    /// The fraction, or `None` for text that is not a number.
    fn parse(&self, text: &str, _current: &PropertyValue) -> Option<PropertyValue> {
        let percent = text.trim().trim_end_matches('%').parse::<f64>().ok()?;

        Some(PropertyValue::Float(percent / 100.0))
    }
}
```

Register it with `.with_editor("percent", Percent)`, and give a row `PropertyEditor::Custom("percent".into())`.

## Methods

| Method | What it does |
|---|---|
| `properties()` / `property(name)` / `value(name)` | The rows as the source last listed them. |
| `set_source(source)` / `source()` | Replaces or reads the source; a new source is listed the next time the grid is drawn. |
| `refresh()` | Lists the source again, after your application changed what it shows. |
| `set_value(name, value)` | Changes a value as the user would: it is applied and `PropertyChanged` is posted. Use it for undo and redo. |
| `reset(name)` | Sets a value back to its default, as Delete does. |
| `categories()` / `set_collapsed(category, collapsed)` / `is_collapsed(category)` | The categories in order, and collapsing them. |
| `get_divider()` / `set_divider(width)` | The width of the name column. |
| `select(name)` / `selected()` / `editing()` | The selected property, and the one being typed in. |
| `rows()` / `row_at(point)` / `row_rect(row)` / `value_rect(name)` | Where each row and value is. |
| `display_text(property)` / `parse_text(property, text)` | How a value is shown, and how typed text is read. |
| `invalid()` | The property whose typed value was not applied, marked in the grid. |
| `set_bindable(names)` / `is_bindable(name)` / `bind_rect(name)` | The rows with a bind button, and where a row's button is. |
| `set_linked(names)` / `is_linked(name)` | The rows marked as bound. |
| `scrubbing()` | The drag value being dragged and the value it shows. |
| `register_editor(kind, editor)` | Adds a custom editor after the grid is made. |
| `editor()` / `menu()` | The text field and menu parts. |
| `scroll_bar_shown()` / `get_scroll()` | Whether the scroll bar (the `"scroll"` part, `SCROLL_PART`) is showing, and the first row shown. |

Every [common widget method](../widgets) works too. A `background` or `font` set with `set_style` replaces the grid's fill or the font.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a category header | Collapses or expands it. |
| Click a name | Selects the property. |
| Click a bind button | Selects the property and posts `PropertyBindRequested`. |
| Click a value | Selects it and edits it: a check box toggles, a choice opens its list, anything else opens the text field in place. Read-only values are only selected. |
| Drag a drag value sideways | Changes it; the change is applied on release. A click without moving types it instead. |
| Return | In the text field: commits, or marks text that is not valid and keeps the field open. On a selected property: edits it, as a click on the value does. |
| Escape | In the text field: cancels, and clears the mark of text that was not valid. |
| Click elsewhere | Commits the text field. |
| Drag the divider | Resizes the columns; the pointer becomes a column-resize arrow over it. |
| Up / Down | Selects the previous or next property. |
| Left / Right | Collapses or expands the selected property's category. |
| F2 | Edits the selected property. |
| Space | Toggles a selected check box. |
| Delete | Resets the selected property to its default. |
| Wheel | Scrolls three rows a step. |
| Drag or click the scroll bar | Scrolls the rows. The scroll bar shows by itself while there are more rows than fit, and hides once they fit. |

A screen reader hears a group named "Properties", with the selected property and its value as its value.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PropertyChanged { id, name, old, new }` | A value is committed: typed, chosen, toggled, reset, or set with `set_value` | `on_property_change(id, \|state, ui, id, change\| ..)` |
| `PropertyRefused { id, name, text }` | A value is not applied: the typed text is not valid, or the source refuses it | `on_property_refused(id, \|state, ui, id, refused\| ..)` |
| `PropertyPickRequested { id, name }` | A `Picker` value is clicked, or Return is pressed on it | `on_property_pick(id, \|state, ui, id, request\| ..)` |
| `PropertyBindRequested { id, name }` | A row's bind button is clicked (see `set_bindable`) | `on_custom::<PropertyBindRequested, _>(\|state, ui, source, request\| ..)` |

All four are [custom events](../events/custom-events.md) whose payloads are the structs `property_grid::PropertyChanged`, `property_grid::PropertyRefused`, `property_grid::PropertyPickRequested`, and `property_grid::PropertyBindRequested`; `old` and `new` are `PropertyValue`s, so recording undo steps needs nothing else. Nothing is posted when the new value equals the old one. Use `PropertyRefused` to tell the user why a value was refused; `text` is what was typed. The callbacks of the first three come from the `PropertyGridCallbacks` trait, implemented for `Engine`. With a `WidgetProperties` source the core's own `EngineEvent::PropertyChanged` is emitted too.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its parts emit the usual engine events (`MenuOpened`, `MenuClosed`, and the text field's own).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Property Grid**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Delphi's Object Inspector and TValueListEditor, the Qt property browser used by Qt Designer, NeXTSTEP Interface Builder inspectors, Visual Studio's property window. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A color picker (extra widgets 3.4) and a font picker (3.5) as the color and font editors, once they exist; until then colors are typed as hex and fonts as text.
- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's inspector is built on it: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
