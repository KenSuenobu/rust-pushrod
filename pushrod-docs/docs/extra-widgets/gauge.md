---
sidebar_position: 4.65
title: Gauge
description: "A read-only analog dial with a scale, colored ranges, and a needle, for dashboards and instrument panels."
---

# Gauge

`Gauge` (module `pushrod_extra_widgets::dial`, registered as `extra.gauge`) is the read-only style of the [dial](dial.md): a labelled scale, colored ranges, a needle, and the value as text. Use it to show a measurement on a dashboard or instrument panel. To let the user set a value, use a `Dial`.

![Six gauges: a speed of 45 in the thin green range; 78 in the amber range; 95 in the thick red range; a needle gliding toward 80; a pressure gauge without ranges; and a disabled, dithered gauge](/img/screenshots/gauge.png)

```mermaid
flowchart LR
    Set["set_value"] --> Shown["Value text and<br/>screen reader update"]
    Set -->|"no smoothing"| Jump["Needle jumps"]
    Set -->|"smoothing"| Tick["request_animation"] --> Glide["Needle glides"]
```

## Creating one

```rust checked title="src/dashboard.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::dial::Gauge;

/// Adds a speed gauge.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
///
/// # Returns
///
/// The gauge's ID.
pub fn build(engine: &mut Engine<()>) -> WidgetId {
    engine.add_widget(
        Gauge::new(0.0, 100.0)
            .warning(70.0)
            .danger(90.0)
            .label("Speed")
            .unit("km/h")
            .smoothing(true)
            .at(20, 20),
    )
}

/// Shows a new speed.
///
/// # Arguments
///
/// * `engine` - The engine that holds the gauge.
/// * `gauge` - The gauge's ID.
/// * `speed` - The speed to show.
pub fn show(engine: &mut Engine<()>, gauge: WidgetId, speed: f64) {
    if let Some(shown) = engine.widgets().get_as_mut::<Gauge>(gauge) {
        shown.set_value(speed);
    }

    // A smoothed needle glides on animation ticks.
    engine.widgets().request_animation(gauge);
}
```

| Method | What it does |
|---|---|
| `Gauge::new(min, max)` | A gauge at `min`, 172 pixels square, with five labelled intervals. Reversed bounds are swapped. |
| `.value(n)`, `set_value(n)`, `get_value()` | The value, held to the range. |
| `set_range(min, max)`, `range()` | The range of the scale. |
| `.warning(n)`, `set_warning(..)`, `get_warning()` | The value past which the scale is in the warning range. |
| `.danger(n)`, `set_danger(..)`, `get_danger()` | The value past which the scale is in the danger range. |
| `.ticks(n)`, `set_ticks(n)`, `get_ticks()` | The labelled intervals, at most 20, each with five minor ones; 0 draws no ticks. |
| `.label("Speed")`, `set_label(..)`, `get_label()` | What is measured, written on the face and read as the gauge's name. |
| `.unit("km/h")`, `set_unit(..)`, `get_unit()` | The unit after the value. |
| `.smoothing(true)`, `set_smoothing(..)`, `is_smoothing()` | Whether the needle glides to a new value. |
| `.at(x, y)`, `.size(w, h)` | Position and size. A small gauge leaves out the tick labels and label, a smaller one the value too. |

In a form file, `extra.gauge` takes the common properties, `min` (default 0), `max` (default 100), `value` (default `min`), `warning`, `danger`, `ticks` (default 5), `label`, `unit`, and `smoothing`.

## Ranges

With a warning or danger value, the scale is banded: thin and green for normal, thicker and amber past the warning value, thickest and red past the danger value, so the ranges read without color. Both are upper thresholds: a value is past one when it is higher. With neither, the scale is plain. A danger value below the warning value leaves no warning range.

## Smoothing

With smoothing on, `set_value` changes the value text at once and the needle glides after it. The glide runs on animation ticks, so ask for one after each change: `ui.widgets().request_animation(id)` in a callback, or `engine.widgets().request_animation(id)` outside one. Without it, the needle stays where it was. With reduced motion on, or while the gauge is hidden or disabled, the needle jumps. Under a hidden parent, such as a tab that isn't showing, the needle catches up when the gauge is shown again.

## Input, events, and screen readers

The gauge takes no mouse or keyboard input, never has the focus, and emits no events. A screen reader hears a read-only value and its range, named by the label, such as "Speed, 78 km/h, warning". A new value is announced without the focus moving, once the screen reader has finished what it is saying.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Gauge**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the analog meters of car and aircraft instrument panels, National Instruments LabVIEW's Meter and Gauge indicators, Grafana's gauge panel, and the Windows Forms AGauge control. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
