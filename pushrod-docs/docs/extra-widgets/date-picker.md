---
sidebar_position: 4.95
title: Date picker
description: "A date field with a drop-down month calendar."
---

# Date picker

Typing dates is error-prone and formats differ; a calendar makes the choice clear. `DatePicker` (module `pushrod_extra_widgets::date_picker`, registered as `extra.date_picker`) is a masked [text field](../widgets/text-field.md) with a button that opens a [calendar](calendar.md) in a [popover](popover.md). The date typed and the date chosen are always the same one.

![A date field showing 11/24/2026 with its button pressed, and below it a popover with a November 2026 calendar: the 24th selected and the 25th outlined as today](/img/screenshots/date-picker.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Closed: type or step a date (ValueChanged)
    Closed --> Open: button or Alt+Down (PopoverOpened)
    Open --> Closed: choose a day (ValueChanged)
    Open --> Closed: Escape or outside press
```

## Creating one

```rust checked title="src/due.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::date_picker::{DatePicker, DatePickerCallbacks};

/// Adds a picker for a due date, which can't be before today.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen date.
pub fn build(engine: &mut Engine<Option<Date>>) {
    let due = engine.add_widget(DatePicker::new().min(Date::today()).at(52, 12));

    engine.on_date_change(due, |chosen, _ui, _id, date| *chosen = Some(date));
}
```

| Method | What it does |
|---|---|
| `DatePicker::new()` | An empty field without limits, 146 by 26 pixels, that writes dates as the [locale](../guides/localization.md) does. |
| `.value(date)`, `set_value(..)`, `get_value()` | The date, or `None` while there is none. |
| `.format(order, separator)` | Writes dates in this order, such as `DateOrder::DayMonthYear` with `'.'`, whatever the locale. |
| `.min(date)`, `.max(date)`, `set_limits(min, max)`, `limits()` | The first and last date allowed. |
| `.today(date)` | Uses this day as today, instead of the computer's date. |
| `calendar()` | The `Calendar` in the popover, to set its marks or first weekday. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

The month and the day are always written with two digits and the year with four. Changing the picker from code emits no event, and a date outside the limits is moved to the nearest one inside them.

The parts `"field"`, `"button"`, and `"popover"` are ordinary widgets; find them with `part(..)`.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Type a date in the field | The value changes as soon as the text is a date within the limits. |
| Return, or leave the field | A date outside the limits moves to the nearest one; text that is not a date is put back. |
| Up, Down in the field | Steps the day, month, or year under the caret, and selects it. The day goes round within its month and the month within its year. An empty field starts from today. |
| Press the button, or Alt+Down in the field | Opens the calendar. The button also closes it. |
| Click a day, or press Space or Return on it | Fills the field and closes the calendar. |
| Escape, or a press outside | Closes the calendar and keeps the value. |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The user types, steps, or chooses another date | `on_value_change(id, \|state, ui\| ..)` |
| `DateChanged { id, date }` (a custom event) | With each `ValueChanged` | `on_date_change(id, \|state, ui, id, date\| ..)`, from `DatePickerCallbacks` |

The popover also posts `PopoverOpened` and `PopoverClosed` under its own ID.

## In a form file

`extra.date_picker` takes the common properties and these, all text. A date is written `2026-11-24`.

| Property | What it holds | Default |
|---|---|---|
| `format` | `mm/dd/yyyy`, `dd.mm.yyyy`, `yyyy-mm-dd`, or another separator; empty for the locale's | empty |
| `min`, `max` | The first and last date allowed, or empty | empty |
| `value` | The date, or empty | empty |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Date Picker**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QDateEdit, KDE KDateComboBox, Win32 date and time picker, GTK date entries, the Mac OS 8 clock control. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
