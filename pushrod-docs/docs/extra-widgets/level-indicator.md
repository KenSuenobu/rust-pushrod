---
sidebar_position: 4.7
title: Level indicator
description: "A bar showing a level against warning and critical thresholds, continuous or in segments."
---

# Level indicator

Disk usage, battery, signal strength, and password strength are levels, not progress: they don't move toward done, and they need warning and critical marks. `LevelIndicator` (module `pushrod_extra_widgets::level_indicator`, registered as `extra.level_indicator`) is one filled bar or a row of segments, with optional text. For a task's progress, use the [progress bar](../widgets/progress-bar.md).

![Five steps: a bar at 45 GB of 100 GB; hatched past the warning at 80 GB; dithered past critical at 96 GB; four of five segments, the fourth dithered; and an editable one clicked to three of five](/img/screenshots/level-indicator.png)

```mermaid
flowchart LR
    Level["The level"] --> Solid["Solid up to<br/>the warning value"]
    Solid --> Hatched["Hatched past<br/>warning"]
    Hatched --> Dithered["Dithered past<br/>critical"]
    Input["Click or key<br/>(editable only)"] --> Level
    Input --> Event["ValueChanged"]
```

## Creating one

```rust checked title="src/disk.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::level_indicator::LevelIndicator;

/// Adds a disk usage meter.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
pub fn build(engine: &mut Engine<()>) {
    engine.add_widget(
        LevelIndicator::new(0.0, 100.0)
            .value(80.0)
            .warning(70.0)
            .critical(90.0)
            .text("80 GB of 100 GB")
            .at(20, 20),
    );
}
```

| Method | What it does |
|---|---|
| `LevelIndicator::new(min, max)` | A continuous bar at `min`, 206 by 44 pixels, display only. Reversed bounds are swapped. |
| `.value(n)`, `set_value(n)`, `get_value()` | The level, limited to the range. Setting it emits no event. |
| `set_range(min, max)`, `range()` | The range. |
| `.warning(n)`, `set_warning(..)`, `get_warning()` | The value past which the fill is hatched. `set_warning(None)` removes it. |
| `.critical(n)`, `set_critical(..)`, `get_critical()` | The value past which the fill is dithered. `set_critical(None)` removes it. |
| `.level_style(s)`, `set_level_style(..)`, `get_level_style()` | `LevelStyle::Continuous`, or `LevelStyle::Discrete(n)` for up to 100 segments. |
| `.text(t)`, `set_text(..)`, `get_text()` | Your own text. It doesn't follow the value by itself. |
| `.text_placement(p)`, `set_text_placement(..)`, `get_text_placement()` | `TextPlacement::Below` (the default), `Inside`, or `Beside`. |
| `.editable(true)`, `set_editable(..)`, `is_editable()` | Whether the user can set the value. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The bar follows the width and stays 18 pixels high. |

In a form file, `extra.level_indicator` takes the common properties, `min` (default 0), `max` (default 100), `value` (default `min`), `warning`, `critical`, `segments` (default 0, one continuous bar), `text`, `text_placement` (`below`, `inside`, or `beside`), and `editable`.

## Thresholds

Both thresholds are upper ones: a level is past them when it is higher. They read without color:

- A continuous bar is solid up to the warning value, hatched past it, and dithered past the critical value. A notch below the bar marks each threshold.
- A segment fills once the level reaches its end. A filled segment that reaches past the warning value is dithered, and one that reaches past the critical value is hatched and dithered.

Colors set with `set_style` change the fill (`foreground`), the frame (`border_color`), and the bar's background (`background`) for each visual state.

```rust checked
use pushrod_extra_widgets::level_indicator::{LevelIndicator, LevelStyle};

/// Returns a password strength meter of five segments that the user cannot change.
pub fn strength() -> LevelIndicator {
    LevelIndicator::new(0.0, 5.0)
        .level_style(LevelStyle::Discrete(5))
        .value(3.0)
}
```

## Text

Text goes below the bar, inside it, or beside it. Inside, it sits on a small plate so that it reads over any fill: at the right end of the bar, or at the left end when the fill reaches too far for that. Text wider than about half the bar can still hide where the fill ends. Beside, the bar gives up 118 pixels of the width, so stacked indicators line up; make the widget wider to keep the bar long. Text too long for its place is cut short.

## Mouse and keyboard

An indicator only displays until you make it editable. An editable one takes keyboard focus.

| Input | What it does |
|---|---|
| Click on the bar | Sets the value there, or fills up to the segment clicked. |
| Click on the bar's left edge | The smallest value. |
| Right, Up / Left, Down | One segment, or a hundredth of the range, more or less. |
| Home / End | The smallest or largest value. |

A screen reader hears the value and its range, or your text in place of the value.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The user sets the value of an editable indicator | `on_value_change(id, \|state, ui\| ..)`; read the value with `ui.get::<LevelIndicator>(id)` |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Level Indicator**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSLevelIndicator, GTK GtkLevelBar, KDE KCapacityBar, AmigaOS fuelgauge.gadget, MUI Levelmeter. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
