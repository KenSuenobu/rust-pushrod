---
sidebar_position: 4.5
title: Segmented control
description: "A row of joined buttons with shared borders: pick one of them, or switch each on and off."
---

# Segmented control

View switches (Day / Week / Month) and formatting toggles (Bold / Italic / Underline) read better as one joined control than as separate radio buttons or check boxes. `SegmentedControl` (module `pushrod_extra_widgets::segmented_control`, registered as `extra.segmented_control`) is that control. Its segments share their borders, and the selected ones are inverted.

![Five steps: a Day, Week, Month control with Week inverted; Month clicked and inverted; a B, I, U, S control with B and U on; I toggled on; and a control with Day selected and Month disabled](/img/screenshots/segmented-control.png)

```mermaid
flowchart LR
    Choose["Click a segment,<br/>or Space on it"] --> Mode{Mode}
    Mode -->|One| One["Select it,<br/>turn the others off<br/>(SelectionChanged)"]
    Mode -->|Many| Many["Turn it on or off<br/>(Toggled)"]
```

## Creating one

```rust checked title="src/toolbar_controls.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::segmented_control::{
    Segment, SegmentMode, SegmentedControl, SegmentedControlCallbacks,
};

/// Adds a view switch and a row of style toggles.
///
/// # Arguments
///
/// * `engine` - The engine to add the controls to; its state is the view shown.
pub fn build(engine: &mut Engine<usize>) {
    let days = [
        Segment::new("Day"),
        Segment::new("Week").selected(true),
        Segment::new("Month"),
    ];
    let view = engine.add_widget(SegmentedControl::new(SegmentMode::One, days).at(20, 20));
    engine.on_segment_selected(view, |shown, _ui, _id, index| *shown = index);

    let styles = engine.add_widget(
        SegmentedControl::new(SegmentMode::Many, ["B", "I", "U", "S"].map(Segment::new))
            .at(20, 60)
            .size(157, 26),
    );
    engine.on_segment_toggled(styles, |_shown, _ui, _id, _index, _on| {});
}
```

| Method | What it does |
|---|---|
| `SegmentedControl::new(mode, segments)` | A control 26 high, with 70 pixels for each segment. `SegmentMode::One` allows one segment on; `SegmentMode::Many` any number. |
| `.fit_labels(true)` | Sizes each segment to its own content instead of sharing the width equally. A layout gives the control the width they need. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |
| `get_mode()`, `get_segment(index)` | The mode, and a segment. |
| `selected()`, `is_selected(index)` | The first selected segment (in `One` mode, the selection), and whether a segment is on. |
| `set_selected(index, on)` | Turns a segment on or off from code. Emits no event. |
| `set_disabled(index, disabled)` | Disables or enables a segment. |
| `Segment::new(text)` | A segment with text. |
| `.icon(path)` | Adds an image before the text, inverted while the segment is. Use empty text for an icon alone. |
| `.selected(true)`, `.disabled(true)` | Its starting state. |

In a form file, `extra.segmented_control` takes the common properties, `segments` (one label per line), `mode` (`one` or `many`), and `fit_labels`. Icons and disabled segments are set from code.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a segment | Selects it (`One`) or toggles it (`Many`). Releasing away from it does nothing. |
| Left, Up / Right, Down | Moves the focus outline to the previous or next enabled segment, wrapping around. Left and Right swap in a right-to-left window. |
| Space | Selects or toggles the outlined segment. |

A disabled segment is washed out, cannot be clicked, and is skipped by the arrow keys. Disabling the whole control does the same to all of them.

While the control has focus, a screen reader hears the outlined segment and whether it is on; otherwise it hears the selected segments. A segment without text is named by its position, such as "segment 2".

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | A segment selected (`One`) | `on_selection_change(id, \|state, ui\| ..)` |
| `SegmentSelected { id, index }` | The same, with its position | `on_segment_selected(id, \|state, ui, id, index\| ..)` |
| `Toggled { id, checked }` | A segment toggled (`Many`) | `on_toggle(id, \|state, ui, on\| ..)` |
| `SegmentToggled { id, index, on }` | The same, with its position | `on_segment_toggled(id, \|state, ui, id, index, on\| ..)` |

`SegmentSelected` and `SegmentToggled` are [custom events](../events/custom-events.md); their callbacks come from the `SegmentedControlCallbacks` trait, implemented for `Engine`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Segmented Control**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSSegmentedControl, GTK linked button boxes and GtkStackSwitcher, Qt exclusive QButtonGroup of tool buttons, Delphi TButtonGroup. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
