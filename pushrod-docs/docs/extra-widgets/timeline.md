---
sidebar_position: 10.7
title: Timeline
description: "Bars over time with dependencies, milestones and progress, on a zoomable time axis."
---

# Timeline

Project and planning applications show work over time and what waits for what. `Timeline` (module `pushrod_extra_widgets::timeline`, registered as `extra.timeline`) is a Gantt chart: rows of tasks and milestones over a time axis that zooms from hours to years, with arrows from each item to those that wait for it. It can let the user move and resize the bars by dragging.

![Five frames of the timeline: a plan of four tasks and two milestones with arrows between them and a line at now; a bar dragged two days later, dithered where it would land; a bar's right edge dragged later; the same plan zoomed in to days with a row selected; and zoomed out to months](/img/screenshots/timeline.png)

```mermaid
flowchart LR
    App["The application"] -->|"items(..), set_items(..)"| Rows["Rows: tasks and milestones"]
    Rows --> Chart["Bars, diamonds, and arrows<br/>on the time axis"]
    Zoom["Ctrl+wheel, + and -"] -->|"Hours ... Years"| Chart
    Chart -->|"drag a bar, a diamond, or an edge<br/>(when editable)"| Changed["TimelineChanged"]
    Changed --> App
```

## The items

The timeline holds its rows, top to bottom, as `TimelineItem`s:

| Constructor | What it is |
|---|---|
| `TimelineItem::task(id, name, start, end)` | A bar from one moment to another. A task of whole days ends at midnight after its last day. One that would end before it starts ends when it starts. |
| `TimelineItem::milestone(id, name, at)` | A diamond at one moment, such as a review or a release. |

Each moment is a `(Date, Time)` pair: the calendar's [`Date`](calendar.md#dates) and the time field's [`Time`](time-field.md), to the minute. Add to an item with `.progress(done)`, from 0 to 1, how much of a task is done, and with `.after(id)`, once for each item it waits for. Read one with `id()`, `name()`, `start()`, `end()`, `get_progress()`, `is_milestone()`, and `dependencies()`.

## Creating one

```rust checked title="src/plan.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::time_field::Time;
use pushrod_extra_widgets::timeline::{
    Timeline, TimelineCallbacks, TimelineItem, TimelineZoom,
};

/// Returns midnight at the start of a day of November 2026.
fn november(day: u8) -> (Date, Time) {
    (Date::new(2026, 11, day).unwrap_or_else(Date::today), Time::default())
}

/// Adds a plan of two tasks and a milestone that the user can drag; the state counts the
/// changes.
///
/// # Arguments
///
/// * `engine` - The engine to add the timeline to.
pub fn build(engine: &mut Engine<u32>) {
    let plan = engine.add_widget(
        Timeline::new()
            .items([
                TimelineItem::task(1, "Research", november(2), november(7)).progress(1.0),
                TimelineItem::task(2, "Design", november(9), november(18))
                    .progress(0.6)
                    .after(1),
                TimelineItem::milestone(3, "Review", november(20)).after(2),
            ])
            .zoom(TimelineZoom::Weeks)
            .editable(true)
            .at(10, 10),
    );

    engine.on_timeline_change(plan, |changes, _ui, _id, _change, _item| *changes += 1);
}
```

| Method | What it does |
|---|---|
| `Timeline::new()` | An empty timeline, 600 by 300 pixels, at `TimelineZoom::Days`, not editable. |
| `.items(items)`, `set_items(..)`, `get_items()` | The rows, top to bottom. Replacing them keeps the selection if its item is still there. |
| `.zoom(zoom)`, `set_zoom(..)`, `get_zoom()` | How much time the chart fits; see [Zoom](#zoom). |
| `.editable(on)`, `set_editable(..)`, `is_editable()` | Whether the user may drag the items. Off by default. |
| `.list_width(w)`, `set_list_width(..)`, `get_list_width()` | The width of the list of names, from 40 to 400 pixels; 150 by default. |
| `.now(date, time)` | The time the line is drawn at, instead of the computer's clock. |
| `selected()`, `select(..)` | The number of the selected item, or `None`. Selecting scrolls its row into view. |
| `scroll_to(date, time)` | Scrolls the time so that a moment is at the chart's left edge. |
| `item_bounds(id)` | Where an item's bar or diamond is drawn, to open an editor or a popover beside it. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

Changing the timeline from code emits no event. Until the user or `scroll_to` scrolls it, the time axis starts just before the first item.

## What it draws

| Part of the chart | How it looks |
|---|---|
| Task | A gray bar with a black border, black from its start as far as it is done, and the share done beside it, such as `60%`. |
| Milestone | A black diamond 13 pixels across, centered on its moment, with its date beside it. |
| Arrow | From the end of each item an item waits for, out 6 pixels, down to its row, and into its start with a head. When the start is before the end, the arrow goes back between the rows first. |
| Now | A line down the chart, with a mark in the axis. |
| Selected row | Its name and its bar inverted; a selected milestone is hollow. |
| Dragged item | Washed out where it was, and dithered where it would land. |

The list of names at the left and the chart scroll up and down together.

## Zoom

| Zoom | Scale | The axis's bands | A drag moves by |
|---|---|---|---|
| `TimelineZoom::Hours` | 48 pixels an hour | days over hours | 15 minutes |
| `TimelineZoom::Days` (the default) | 28 pixels a day | months over days | a day |
| `TimelineZoom::Weeks` | 10 pixels a day | months over weeks | a day |
| `TimelineZoom::Months` | 3 pixels a day | years over months | a day |
| `TimelineZoom::Years` | 120 pixels a year | decades over years | a day |

The name of a unit that started before the chart stays at its left edge. The month and weekday names, the way dates are written, and the first day of the week follow the [locale](../guides/localization.md). Times are wall-clock times: the timeline knows no time zones, so convert your items and give the time there with `.now(date, time)`.

### In a form file

`extra.timeline` takes the common properties and these. It starts with no rows; give it its items with `set_items`.

| Property | What it holds | Default |
|---|---|---|
| `zoom` | `hours`, `days`, `weeks`, `months`, or `years` | `days` |
| `editable` | Whether dragging moves and resizes (a bool) | `false` |
| `list_width` | Pixels, from 40 to 400 (a number) | 150 |

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a row, its name, or its bar | Selects it. |
| Drag a bar or a milestone (editable) | Moves it in time. |
| Drag the left or right edge of a bar (editable) | Changes when it starts or ends. A bar is never shorter than one step, unless it already was. |
| Wheel, the `"rows"` scroll bar | Scrolls the rows. |
| Shift+wheel, sideways wheel, the `"time"` scroll bar, Left, Right | Scrolls the time. |
| Up, Down | Selects the row above or below. |
| Ctrl+wheel, `+`, `-` | Zooms in or out, keeping the time under the pointer, or at the middle of the chart, in place. |
| Home | Shows the time now in the middle of the chart. |
| Escape | Abandons a drag. |

## Parts

`Timeline` is a composite. Its parts can be retrieved and restyled:

| Part | Widget | What it is |
|---|---|---|
| `"rows"` | `ScrollBar` | scrolls the rows and the list of names |
| `"time"` | `ScrollBar` | scrolls the time |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TimelineChanged { id, change, item }` (a custom event) | The user moved an item, or changed when a task starts or ends. `change` is `TimelineChange::Moved` or `Resized`, and `item` is the item as it now is | `on_timeline_change(id, \|state, ui, id, change, item\| ..)`, from `TimelineCallbacks` |
| `SelectionChanged { id }` | The user selected another row, or none | `on_selection_change(id, \|state, ui\| ..)` |

The timeline already holds the change when `TimelineChanged` arrives; save it to your own data, or put the item back with `set_items` to refuse it.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Timeline**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the Gantt Chart view of Microsoft Project, GanttProject, KDE's Calligra Plan (KPlato), OmniPlan, and Frappe Gantt. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
