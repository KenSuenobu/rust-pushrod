# Timeline and Gantt chart: widget roadmap

> **Issue:** [#783](https://github.com/KenSuenobu/rust-pushrod/issues/783) (extra-widgets 7.9) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/timeline.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Bars over time with dependencies, milestones and progress, on a zoomable time axis.

Project tools show work over time and what depends on what.

*Ideas from:* the Gantt Chart view of Microsoft Project, GanttProject, KDE's Calligra Plan (KPlato), OmniPlan, and Frappe Gantt. Names, look, and behavior are Pushrod's own.

## What it does

`Timeline` shows rows of `TimelineItem`s that it holds: a task, a bar from its start to its end that fills from its start as it progresses, or a milestone, a diamond at one moment. An item waits for others (`after`); an arrow runs from the end of each of those to its start, going around between the rows when the start is before the end.

- **Rows**: the list of names at the left and the chart scroll up and down together; the selected row is inverted in the list and its bar inverted in the chart. Beside each bar, the share done; beside each milestone, its date.
- **Time axis**: two bands, the larger unit above the smaller: days over hours, months over days, months over weeks, years over months, or decades over years, with the grid's lines down the chart. The name of a unit that started before the chart stays at its left edge.
- **Zoom**: `TimelineZoom::Hours` (48 pixels an hour), `Days` (28 pixels a day, the default), `Weeks` (10), `Months` (3), and `Years` (120 pixels a year). Ctrl+wheel, `+`, and `-` zoom around the time under the pointer.
- **Now**: a line down the chart at the time now, with a mark in the axis. `now(date, time)` fixes it, for another time zone.
- **Dragging** (when `editable`, off by default): dragging a bar or a milestone moves it; dragging a bar's left or right edge changes when it starts or ends. A drag moves by 15 minutes at hours and by days otherwise, and a bar is never shorter than one step unless it already was.
- **Locale**: the month and weekday names, the way dates are written, and the first day of the week come from Pushrod's locale.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.9: Timeline and Gantt chart](../mockups/xw-7.9-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and lines. A task is a gray bar with a black border, black from its start as far as it is done; a milestone is a black diamond; the selected row inverted; an item being dragged dithered where it would land. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TimelineChanged { id, change, item }` | The user moved an item, or changed when a task starts or ends | `on_timeline_change(id, ..)` |
| `SelectionChanged { id }` | The user selected another row, or none | `on_selection_change(id, ..)` |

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

- [x] Bars, milestones and arrows draw correctly at every zoom level
- [x] Dragging moves and resizes when enabled

## Depends on

Nothing. It uses the calendar's `Date` (extra widgets 3.1, [#260](https://github.com/KenSuenobu/rust-pushrod/issues/260)) and the time field's `Time`, which are already there.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/timeline.rs (new)`, with the time arithmetic and the axis's units in `timeline/axis.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
