---
sidebar_position: 4.96
title: Time field and date-time field
description: "A time entry with steppable parts, and a combined date-and-time field."
---

# Time field and date-time field

Times are best entered part by part with arrows, and many forms need a date and a time together. `TimeField` (module `pushrod_extra_widgets::time_field`, registered as `extra.time_field`) shows `hh:mm[:ss] [AM/PM]` with a [stepper](stepper.md). `DateTimeField` (`extra.date_time_field`) joins a [date picker](date-picker.md) and a time field in one row with one value.

![A time field showing 09:45 AM with its minutes selected, a date-time field showing 11/24/2026 and 09:45 AM, and a time field with seconds showing 11:59:59 PM](/img/screenshots/time-field.png)

```mermaid
flowchart LR
    Keys["Up, Down, or digits"] --> Field["TimeField"]
    Stepper["stepper part"] --> Field
    Field -- ValueChanged --> App["on_value_change"]
    Field -- ValueChanged --> Both["DateTimeField"]
    Picker["date part"] -- ValueChanged --> Both
    Both -- ValueChanged --> App
```

## Creating one

```rust checked title="src/start.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::time_field::{Time, TimeField};

/// Adds a field for a starting time, which steps a quarter of an hour.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen time.
pub fn build(engine: &mut Engine<Time>) {
    let start = engine.add_widget(TimeField::new().step(15).at(62, 12));

    engine.on_value_change(start, move |chosen, ui| {
        if let Some(field) = ui.get::<TimeField>(start) {
            *chosen = field.get_value();
        }
    });
}
```

| `TimeField` method | What it does |
|---|---|
| `TimeField::new()` | Midnight, 118 by 28 pixels, on the 12-hour clock without seconds, stepping one minute. |
| `.value(time)`, `set_value(time)`, `get_value()` | The time. `Time::new(hour, minute, second)` takes a 24-hour hour; text such as `"21:05"` parses too. |
| `.format(TimeFormat::Hour24)` | The 24-hour clock. `TimeFormat::Hour12`, the default, adds AM and PM. |
| `.seconds(true)` | Shows the seconds. Hidden seconds are kept in the value. |
| `.step(minutes)` | How far one step moves the minute, from 1 to 59. Hours and seconds move by one. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

| `DateTimeField` method | What it does |
|---|---|
| `DateTimeField::new()` | Today at midnight, 230 by 28 pixels. |
| `.value(date, time)`, `set_value(date, time)`, `get_value()` | The one value, a `(Date, Time)`. |
| `.date_format(order, separator)` | Writes the date in this order, whatever the [locale](../guides/localization.md). Set it before the field is added. |
| `.format(..)`, `.seconds(..)`, `.step(..)` | As for the time field. |
| `.at(x, y)` | Position. |

The parts are ordinary widgets; find them with `part(..)`: `"stepper"` in a time field, `"date"` and `"time"` in a date-time field. Set a date-time field's value through the field itself: a value set on a part is not seen until the user next changes either one.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a part | Selects it. |
| Up, Down, or the stepper | Changes the selected part. |
| Digits | Type the selected hour, minute, or second. The next part is selected when it is complete. |
| `A`, `P` | Set AM or PM. |
| Tab, Shift+Tab | Go to the next or previous part, then on to the next control. A field reached by the keyboard starts at the hour. |
| Right, Left, `:`, Space | Go to the next part (Left: the previous one). |
| Home, End | Go to the first or last part. |

A part goes round within itself without carrying into the next: a minute after 59 is 00 of the same hour, and on the 12-hour clock an hour after 11 AM is 12 AM. The date picker part works as the [date picker](date-picker.md) does.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The user changes any part | `on_value_change(id, \|state, ui\| ..)`; read the value with `get_value()` |

Changing the value from code emits nothing.

## In a form file

Both take the common properties and these.

| Property | What it holds | Default |
|---|---|---|
| `format` | Text: `12` or `24` | `12` |
| `seconds` | Bool | `false` |
| `step` | Int, minutes from 1 to 59 | `1` |
| `value` | Text: a time such as `21:05`, or for `extra.date_time_field` a date and time such as `2026-11-24 21:05` | `00:00`; today at midnight |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Time Field**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QTimeEdit and QDateTimeEdit, KDE KTimeComboBox and KDateTimeEdit, macOS textual NSDatePicker, the Mac OS 8 clock control, Delphi TTimePicker. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
