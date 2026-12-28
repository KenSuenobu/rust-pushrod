---
sidebar_position: 10.6
title: Scheduler
description: "Events on a day, week, or month grid, created, moved, and resized by dragging."
---

# Scheduler

Planning and calendar applications show what happens when, and let the user change it with the mouse. `Scheduler` (module `pushrod_extra_widgets::scheduler`, registered as `extra.scheduler`) shows the events of a day, a week, or a month, with overlapping events side by side, and lets the user create, move, and resize them by dragging.

![Six frames of the scheduler: a week with timed events, an all-day bar, and two overlapping events side by side; a new event dragged out over empty hours; an event dragged to another day; an event's bottom edge dragged later; the month with the same events as bars and lines and a count of those that don't fit; and one day with the selected event inverted](/img/screenshots/scheduler.png)

```mermaid
flowchart LR
    Model["The application's model<br/>(ScheduleSource)"] -->|"events(first, last)"| Views["Day, week, or month"]
    Views -->|"drag over empty hours or days"| Create["create(event)"]
    Views -->|"drag an event or its edge"| Update["update(event)"]
    Create --> Model
    Update --> Model
    Create -->|accepted| Changed["ScheduleChanged"]
    Update -->|accepted| Changed
    Buttons["Previous, Next, Today,<br/>Day, Week, Month"] --> Shown["ScheduleViewChanged"]
```

## The model

The scheduler holds no events of its own. It shows a `ScheduleSource`, a trait you implement over your own data:

| Method | What the scheduler asks |
|---|---|
| `events(first, last)` | The events with a day from `first` to `last`, in any order. |
| `create(event)` | To keep the event the user dragged out. It arrives with the number `0` and no title; give it both, and return its number, or `None` to refuse it. |
| `update(event)` | To change the event the user moved or resized, which keeps its number and title. Return `false` to refuse. |

The scheduler shares the model as an `Rc<RefCell<..>>`: keep your own clone, change the data whenever you like, and call `refresh()` so the scheduler reads it again.

A `ScheduleEvent` is one of two kinds:

| Constructor | What it is |
|---|---|
| `ScheduleEvent::new(id, title, date, start, minutes)` | A timed event: some minutes of one day. One that would run past midnight ends at midnight. |
| `ScheduleEvent::all_day(id, title, first, last)` | An all-day event: one or more whole days. |

Read one with `id()`, `title()`, `date()`, `last_date()`, `start()`, `minutes()`, and `is_all_day()`; `with_id(..)` and `with_title(..)` give it another number or title. Dates are the calendar's [`Date`](calendar.md#dates) and times the time field's [`Time`](time-field.md).

## Creating one

```rust checked title="src/planner.rs"
use std::cell::RefCell;
use std::rc::Rc;

use pushrod::engine::Engine;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::scheduler::{
    ScheduleEvent, ScheduleSource, ScheduleView, Scheduler, SchedulerCallbacks,
};

/// The application's events.
pub struct Diary {
    /// The events, in no order.
    pub events: Vec<ScheduleEvent>,
}

impl ScheduleSource for Diary {
    fn events(&self, first: Date, last: Date) -> Vec<ScheduleEvent> {
        self.events
            .iter()
            .filter(|event| event.last_date() >= first && event.date() <= last)
            .cloned()
            .collect()
    }

    fn create(&mut self, event: &ScheduleEvent) -> Option<u64> {
        let id = self.events.iter().map(ScheduleEvent::id).max().unwrap_or(0) + 1;

        self.events
            .push(event.clone().with_id(id).with_title("New event"));
        Some(id)
    }

    fn update(&mut self, event: &ScheduleEvent) -> bool {
        match self.events.iter_mut().find(|held| held.id() == event.id()) {
            Some(held) => *held = event.clone(),
            None => return false,
        }

        true
    }
}

/// Adds a scheduler that shows this week of a diary; the state counts the changes the user
/// makes by dragging.
///
/// # Arguments
///
/// * `engine` - The engine to add the scheduler to.
/// * `diary` - The application's events, shared with the scheduler.
pub fn build(engine: &mut Engine<u32>, diary: Rc<RefCell<Diary>>) {
    let planner = engine.add_widget(
        Scheduler::new(diary)
            .view(ScheduleView::Week)
            .snap(15)
            .at(10, 10),
    );

    engine.on_schedule_change(planner, |changes, _ui, _id, _change, _event| *changes += 1);
}
```

| Method | What it does |
|---|---|
| `Scheduler::new(source)` | This week of the source's events, 540 by 420 pixels, scrolled to 8 in the morning. |
| `set_source(source)`, `refresh()` | Shows another source; reads the events of the days shown again. |
| `.view(view)`, `set_view(..)`, `get_view()` | `ScheduleView::Day`, `ScheduleView::Week` (the default), or `ScheduleView::Month`. |
| `.date(date)`, `set_date(..)`, `get_date()` | The day shown, or a day of the week or month shown. Today by default. |
| `visible_range()` | The first and last day shown. The month shows six weeks, from the week its first day is in. |
| `.snap(minutes)`, `set_snap(..)`, `get_snap()` | The minutes a dragged time snaps to, from 1 to 720; 30 by default. Also the shortest event a drag makes. |
| `.time_format(format)`, `set_time_format(..)`, `get_time_format()` | `TimeFormat::Hour12` (the default: `9 AM`) or `TimeFormat::Hour24` (`09:00`). |
| `.first_weekday(day)`, `set_first_weekday(..)`, `get_first_weekday()` | The day in the first column. By default it follows the [locale](../guides/localization.md). |
| `.now(date, time)` | The day inverted as today and the time the line is drawn at, instead of the computer's clock. |
| `selected()`, `select(..)` | The number of the selected event, or `None`. |
| `scroll_to(time)` | Scrolls the hours so that a time is at the top. |
| `event_bounds(id)`, `event_at(point)` | Where an event is drawn, to open an editor or a popover beside it; and the event under a point, for a context menu. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

Changing the scheduler from code emits no event.

## The views

| View | What it shows |
|---|---|
| Day, Week | The hours run down the view, 40 pixels each, and scroll. A timed event is a box over the time it takes, with its title and, where it is high enough, its times. All-day events are bars above the hours. Today's heading is inverted, and a line marks the time now. |
| Month | Six weeks. All-day events are bars across their days, and timed events are lines with their start time. A day with more than fit shows a count, such as `+2 more`; clicking it opens that day. |

Events that overlap in the day and week views are laid out side by side. Events that overlap, directly or through others, form a group; each takes the first column that is free when it starts, and all of them are as wide as one column of the group. An event that starts when another ends does not overlap it.

## Time zones and locale

Events are in wall-clock time, and the scheduler knows no time zones: Pushrod's [locale](../guides/localization.md) has none. To show another time zone, convert your events to it in your `ScheduleSource`, and tell the scheduler what time it is there with `.now(date, time)`.

The month and weekday names, the way dates are written in the title, and the first day of the week follow the locale. Right to left, the days run from the right and the buttons swap ends.

### In a form file

`extra.scheduler` takes the common properties and these. It starts with no events and refuses changes until you give it a source with `set_source`.

| Property | What it holds | Default |
|---|---|---|
| `view` | `day`, `week`, or `month` | `week` |
| `date` | A day such as `2026-11-24`, or empty for today | today |
| `snap` | Minutes, from 1 to 720 (a number) | 30 |
| `time_format` | `12` or `24` | `12` |
| `first_weekday` | `monday` to `sunday`, or empty for the locale's | empty |

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click an event | Selects it. A click on empty hours or days selects nothing. |
| Drag over empty hours | Creates a timed event from the first slot touched to the last. |
| Drag over empty days of the all-day row or the month | Creates an all-day event over those days. |
| Drag an event | Moves it, to another day too. In the month it keeps its time. |
| Drag the top or bottom edge of a timed event | Changes when it starts or ends. |
| Drag the left or right edge of an all-day bar (day and week) | Changes its first or last day. |
| Click `+2 more` | Opens that day. |
| Wheel, scroll bar, Up, Down | Scrolls the hours. |
| Left, Right | Selects the event before or after, in order of time (swapped right to left). |
| Page Up, Page Down | The day, week, or month before or after. |
| Home | Today. |
| Escape | Abandons a drag. |

Dragged times snap to the `snap`, and an event is never resized shorter than that. A timed event stays within its day: it can't be dragged past midnight. While an event is dragged, it is dithered where it would land.

## Parts

`Scheduler` is a composite. Its parts can be retrieved and restyled:

| Part | Widget | What it is |
|---|---|---|
| `"previous"`, `"next"` | `GlyphButton` | ◀ and ▶: the day, week, or month before or after |
| `"today"` | `Button` | goes to today |
| `"day"`, `"week"`, `"month"` | `Button` | the views; the one shown stays down |
| `"scroll"` | `ScrollBar` | scrolls the hours; hidden in the month |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ScheduleChanged { id, change, event }` (a custom event) | The source accepted an event the user created, moved, or resized. `change` is `ScheduleChange::Created`, `Moved`, or `Resized`, and `event` is the event as it now is | `on_schedule_change(id, \|state, ui, id, change, event\| ..)`, from `SchedulerCallbacks` |
| `ScheduleViewChanged { id, view, first, last }` (a custom event) | The user went to other days or another view | `on_schedule_view_change(id, \|state, ui, id, view, first, last\| ..)`, from `SchedulerCallbacks` |
| `SelectionChanged { id }` | The user selected another event, or none | `on_selection_change(id, \|state, ui\| ..)` |

The source already holds the change when `ScheduleChanged` arrives. Use it to save, or to open an editor for a new event's title beside `event_bounds(event.id())`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Scheduler**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the day, week, and month views of Microsoft Outlook's calendar, Apple Calendar, KDE KOrganizer's agenda view, GNOME Calendar, and Mozilla Thunderbird's calendar. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
