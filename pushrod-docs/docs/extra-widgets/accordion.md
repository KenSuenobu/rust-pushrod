---
sidebar_position: 9.8
title: Accordion
description: "A stack of titled sections where opening one closes the others, with the open one filling the height and scrolling its content."
---

# Accordion

`Accordion` (module `pushrod_extra_widgets::accordion`, registered as `extra.accordion`) is a **stack of titled sections where opening one closes the others**: tool boxes and option panels with many sections that have to fit in a narrow column.

![Two steps: a tool box of four sections, Shapes, Text, Colors, and Layers, with Shapes open over a row of drawing tools; then Colors clicked, which closes Shapes and opens Colors (SectionChanged(2))](/img/screenshots/accordion.png)

- **Click a header** to open its section and close the open one. Clicking the open section's header leaves it open.
- **The open section fills the height** the headers leave, and scrolls its content when it does not fit, with a [container](../widgets/container.md)'s scroll bars.
- **Multiple mode** (`.multiple(true)`): sections open and close independently, and the open ones share the height equally.

```mermaid
flowchart LR
  C[Click a header, Space, or Return] --> Q{Section open?}
  Q -->|No| O[Open it, close the other] --> E[SectionChanged]
  Q -->|Yes, multiple mode| X[Close it]
  Q -->|Yes, one at a time| N[Nothing changes]
```

## Creating it

```rust checked title="src/tools.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::accordion::{Accordion, AccordionCallbacks};
use pushrod_widgets::check_box::CheckBox;

/// What the tool box remembers.
#[derive(Debug, Default)]
pub struct Tools {
    /// The section last opened.
    pub section: usize,
}

/// Adds a tool box with a check box in its "Colors" section.
///
/// # Arguments
///
/// * `engine` - The engine to add the accordion to.
///
/// # Returns
///
/// The accordion's ID.
pub fn build(engine: &mut Engine<Tools>) -> WidgetId {
    let accordion = Accordion::new(["Shapes", "Text", "Colors", "Layers"])
        .at(10, 10)
        .size(220, 176);
    let tools = engine.add_widget(accordion);
    let colors = engine
        .widgets()
        .get_as::<Accordion>(tools)
        .and_then(|accordion| accordion.content(2));

    if let Some(content) = colors {
        engine.add_child_widget(content, CheckBox::new("Web safe").at(8, 8));
    }

    engine.on_section_change(tools, |state, _ui, _id, index| {
        state.section = index;
    });
    tools
}
```

| Builder | What it sets | Default |
|---|---|---|
| `Accordion::new(titles)` | One section for each title, the first one open. | |
| `.multiple(on)` | Whether several sections can be open at once. | `false` |
| `.open(index)` | Opens a section, counting from 0. | 0 |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size. Each header takes 24 pixels of the height. | 200, 200 |

In a form file, `extra.accordion` takes the common properties, `sections` (text, one title per line), `multiple` (bool), and `open` (int, -1 for none). The application adds each section's controls. A saved form keeps the titles, `multiple`, and the first open section; in multiple mode, the other open sections load closed. Once the accordion is added, `set_property` can rename `sections` but not change their number.

## Methods

| Method | What it does |
|---|---|
| `content(index)` | The ID to add a section's controls to, with `Engine::add_child_widget`. Positions are relative to the section's upper left-hand corner. `None` before the accordion is added. |
| `set_open(index, open)` | Opens or closes a section, without posting an event. One at a time, opening a section closes the others. |
| `is_open(index)` | Whether a section is open. |

For each section, the parts are `header:0` (its header) and `section:0` (the [container](../widgets/container.md) that scrolls its content), and so on.

## Keyboard

Tab moves through the headers and the open sections.

| Key | What it does |
|---|---|
| **Up** / **Down** | On a header: moves to the header above or below. |
| **Space** / **Return** | On a header: opens its section. In multiple mode, also closes it. |
| **Alt** + letter | Opens the section whose title has `_` before that letter. |

## Events

| Event | When | Callback |
|---|---|---|
| `SectionChanged { id, index }` | The user opens a section | `on_section_change(id, \|state, ui, id, index\| ..)` |

`SectionChanged` is a [custom event](../events/custom-events.md) whose payload is the struct of the same name. The callback comes from the `AccordionCallbacks` trait, implemented for `Engine`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Disabled:** a disabled accordion's headers can't be clicked, keyed, or focused. `set_open` still works.
- **Events from code:** `set_open` posts no `SectionChanged`. Closing a section posts none either.
- **Focus:** if the section that closes holds the keyboard focus, the focus moves to its header.
- **Small sizes:** with no height left after the headers, no section's content shows.
- **Not animated:** sections open and close at once.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Accordion**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QToolBox, Delphi TCategoryPanelGroup, MUI register-style groups, the side panels of many design tools. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
