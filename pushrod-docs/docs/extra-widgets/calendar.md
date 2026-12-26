---
sidebar_position: 4.9
title: Calendar
description: "A month grid for choosing a day or a range of days."
---

# Calendar

Scheduling and booking screens show a month in the window. `Calendar` (module `pushrod_extra_widgets::calendar`, registered as `extra.calendar`) lets the user choose one day or a range of days, limits the choice, and marks days with a dot.

![Four calendars: November 2026 with today outlined, the 24th selected and dots under two days; the 12th clicked; a range from the 9th to the 13th; and December 2026 after Page Down](/img/screenshots/calendar.png)

```mermaid
flowchart LR
    Day["Click a day,<br/>arrow keys"] --> Limit["Kept within<br/>min and max"]
    Page["Page Up / Page Down"] --> Limit
    Buttons["Previous / next button"] --> Month["MonthChanged"]
    Limit --> Selected["DateSelected"]
    Limit -->|"in another month"| Month
```

## Creating one

```rust checked title="src/due.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::calendar::{Calendar, CalendarCallbacks, Date};

/// Adds a calendar for a due date, which can't be before today.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen date.
pub fn build(engine: &mut Engine<Option<Date>>) {
    let due = engine.add_widget(Calendar::new().min(Date::today()).at(20, 20));

    engine.on_date_select(due, |chosen, _ui, _id, start, _end| *chosen = Some(start));
}
```

| Method | What it does |
|---|---|
| `Calendar::new()` | The current month with nothing selected, 182 by 174 pixels. |
| `.date(date)` | Starts with one day selected, and shows its month. |
| `.range(start, end)` | Lets the user choose a range, and starts with this one. |
| `.mode(mode)`, `set_mode(..)`, `get_mode()` | `CalendarMode::Single` (the default) or `CalendarMode::Range`. |
| `set_selection(..)`, `get_selection()` | The first and last day, the same for one day, or `None`. |
| `.month(date)`, `set_month(..)`, `get_month()` | The month shown, given by any day in it. |
| `.min(date)`, `.max(date)`, `set_limits(min, max)`, `limits()` | The first and last day that can be chosen. Days outside are dithered. |
| `.marks(days)`, `set_marks(..)`, `get_marks()` | The days with a dot under the number. |
| `.first_weekday(day)`, `set_first_weekday(..)`, `get_first_weekday()` | The day in the first column. By default it follows the [locale](../guides/localization.md). |
| `.today(date)` | The day outlined as today, instead of the computer's date. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

Changing the calendar from code emits no event. A selection outside the limits is moved to the nearest day inside them.

### Dates

`Date::new(2026, 11, 24)` returns `None` when there is no such day, and `Date::today()` is the date in the computer's time zone. Read a date with `year()`, `month()`, and `day()`; dates compare in order of time. As text a date is `2026-11-24`, both ways (`to_string()` and `parse()`). To show one to the user, use the locale's [`format_date`](../guides/localization.md).

### In a form file

`extra.calendar` takes the common properties and these, all text. A date is written `2026-11-24`.

| Property | What it holds | Default |
|---|---|---|
| `mode` | `single` or `range` | `single` |
| `first_weekday` | `monday` to `sunday`, or empty for the locale's | empty |
| `min`, `max` | The first and last day that can be chosen, or empty | empty |
| `start`, `end` | The first and last selected day, or empty | empty |
| `month` | Any day of the month shown | the current month |
| `marks` | The marked days, one per line | empty |

The previous and next buttons are [glyph buttons](../widgets/glyph-button.md), the parts `"previous"` and `"next"`. A button is disabled when the limits leave no month to go to. Right to left, the week starts at the right. Colors set with `set_style` change the text and selection (`foreground`), today's outline (`border_color`), and the background for each visual state.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a day | Chooses it. In a range, the first click starts it and the second ends it, in either order. |
| Shift+click a day | Ends the range there. |
| Previous / next button | Shows another month and keeps the selection. Hold it to go on. |
| Left, Right / Up, Down | The day before or after / a week before or after. |
| Page Up / Page Down | A month back or forward, on the same day or the last one of a shorter month. With nothing selected, only the month changes. |
| Shift with an arrow or page key | Moves the end of the range. |
| Space | Does what a click on the focused day does. In a range, the first Space starts it, the arrow and page keys then move its end, and the second Space ends it. |

The keyboard starts from the selection, or from today.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `DateSelected { id, start, end }` (a custom event) | The user changes the selection, also with the first click of a range | `on_date_select(id, \|state, ui, id, start, end\| ..)`, from `CalendarCallbacks` |
| `SelectionChanged { id }` | With each `DateSelected` | `on_selection_change(id, \|state, ui\| ..)` |
| `MonthChanged { id, month }` (a custom event) | The user goes to another month; `month` is its first day | `on_month_change(id, \|state, ui, id, month\| ..)`, from `CalendarCallbacks` |

Use `on_month_change` to load the marks of the month now shown.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Calendar**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: GTK GtkCalendar, Qt QCalendarWidget, KDE KDatePicker, AmigaOS datebrowser.gadget, macOS graphical NSDatePicker, Win32 month calendar control. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
