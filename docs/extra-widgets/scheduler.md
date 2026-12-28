# Scheduler (day, week, month): widget roadmap

> **Issue:** [#782](https://github.com/KenSuenobu/rust-pushrod/issues/782) (extra-widgets 7.8) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** L
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/scheduler.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Events on a day, week, or month grid, created, moved, and resized by dragging.

Planning and calendar apps need more than a month picker.

*Ideas from:* the day, week, and month views of Microsoft Outlook's calendar, Apple Calendar, KDE KOrganizer's agenda view, GNOME Calendar, and Mozilla Thunderbird's calendar. Names, look, and behavior are Pushrod's own.

## What it does

`Scheduler` shows the events of a `ScheduleSource`, a trait the application implements over its own data: the scheduler asks it for the events of the days shown, and gives it what the user drags. The source may refuse a change. An event (`ScheduleEvent`) is timed, some minutes of one day, or all-day, one or more whole days.

- **Day and week**: the hours run down the view, 40 pixels each, and scroll. A timed event is a box over the time it takes; events that overlap are side by side, each as wide as one column of their group. All-day events are bars above the hours. Today's heading is inverted, and a line marks the time now.
- **Month**: six weeks from the week of the month's first day. All-day events are bars, timed events are lines with their start time, and a day with more than fit shows `+2 more`, which opens that day.
- **Creating**: dragging over empty hours makes a timed event; dragging over empty days of the all-day row or the month makes an all-day event. A click alone makes nothing.
- **Moving**: dragging an event moves it, to another day too. In the month it keeps its time.
- **Resizing**: dragging the top or bottom edge of a timed event changes its start or end; dragging the left or right edge of an all-day bar, in the day and week views, changes its first or last day.
- **Snapping**: dragged times snap to `snap` minutes, 30 unless set, and an event is never shorter than that. A timed event stays within one day.
- **Locale and time**: month and weekday names, the way dates are written, the first day of the week, and right-to-left order come from Pushrod's locale. Times are wall-clock times: Pushrod's locale has no time zones, so an application that shows another zone converts its events and says what time it is there with `now`. `time_format` chooses the 12-hour or the 24-hour clock.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.8: Scheduler](../mockups/xw-7.8-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and glyphs; an event is a gray box with a black bar at its start, the selected event and today inverted, and an event being dragged dithered where it would land. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ScheduleChanged { id, change, event }` | The source accepted an event the user created, moved, or resized | `on_schedule_change(id, ..)` |
| `ScheduleViewChanged { id, view, first, last }` | The user went to other days or another view | `on_schedule_view_change(id, ..)` |
| `SelectionChanged { id }` | The user selected another event, or none | `on_selection_change(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Each view shows the same events correctly
- [x] Dragging creates, moves and resizes with snapping
- [x] Overlaps are laid out side by side

## Depends on

Extra widgets: 3.1 ([#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)), whose `Date` it uses.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/scheduler.rs (new)`, with `scheduler/layout.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
