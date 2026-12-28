---
sidebar_position: 10.3
title: Activity list
description: "Rows of jobs with live progress: an icon, a title, a detail line, a determinate or busy progress bar, the speed and time left, and Pause, Resume, Cancel, and Retry, grouped by state and driven by a model any thread can update."
---

# Activity list

`ActivityList` (module `pushrod_extra_widgets::activity_list`, registered as `extra.activity_list`) shows a list of jobs with live progress: transfers, file operations, builds. Each row has an icon, a title, a detail line, a progress bar (determinate, or busy when the amount is unknown), the speed and time left, and the **Pause**, **Resume**, **Cancel**, and **Retry** buttons its job allows. Rows are grouped by state, and finished rows can be cleared.

The list is driven by an `ActivityModel` that the application shares with it and updates **from any thread**. The list **never changes a job itself**: its buttons ask, and the application decides.

It is drawn flat: white, a one-pixel frame, gray group headers, a light rule between rows, and a standard [scroll bar](../widgets) along the right edge. The selected row is inverted, and a pressed button is inverted until it is released.

![Six steps: jobs grouped under Running, Waiting, Done, and Failed, each row with its buttons; Pause clicked, the request reaching the application's model (JobRequested); the job paused, now offering Resume and Cancel; a failed job showing its reason and Retry clicked (JobRequested); Clear removing the finished rows of a group (RowsCleared); and a row selected with the keyboard](/img/screenshots/activity-list.png)

```text
  ActivityList (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    Worker["Worker threads"] -- "add, set_progress,<br/>set_state, fail" --> Model["ActivityModel<br/>(shared, thread-safe)"]
    Model -- "Sender wakes<br/>the run loop" --> List["ActivityList"]
    List -- "button: request" --> Model
    Model -- "take_request" --> Worker
    List -- "JobRequested,<br/>RowsCleared" --> App["Application callbacks"]
```

## Creating it

```rust
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_extra_widgets::activity_list::{
    ActivityList, ActivityListCallbacks, ActivityModel, Job, JobRequest, JobState,
};

let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
let model = ActivityModel::new();

// Changes made on any thread wake the run loop, so the list redraws.
model.connect(engine.sender());

let list = engine.add_widget(ActivityList::new(model.clone()).at(20, 20).size(440, 280));

let job = model.add(
    Job::new("report.pdf")
        .icon("icon:arrow-up")
        .detail("0 MB of 85 MB")
        .state(JobState::Running),
);

// A worker reports progress and acts on the list's requests.
let worker = model.clone();

std::thread::spawn(move || {
    worker.set_progress(job, Some(0.4), "4.2 MB/s", None);

    if worker.take_request(job) == Some(JobRequest::Cancel) {
        worker.set_state(job, JobState::Cancelled);
    }
});

// Or follow the requests on the UI thread.
engine.on_job_request(list, |_state, _ui, _list, _job, request| {
    println!("asked to {request:?}");
});
```

`ActivityList::new(model)` makes a list 440 by 300 pixels; `.at(x, y)` and `.size(w, h)` place it. `model()` returns the model, and `selected()` and `select(job)` read and set the selected row. From the registry, `extra.activity_list` makes a list over an empty model: take a clone with `model()` and add the jobs.

## Jobs

A `Job` is made with `Job::new(title)` and these builders:

| Builder | What it sets |
|---|---|
| `detail(text)` | The second line, such as `34 MB of 85 MB`. |
| `icon(path)` | An image path or icon reference drawn before the title, such as `icon:arrow-up`. |
| `state(state)` | The `JobState`: `Waiting` (the default), `Running`, `Paused`, `Done`, `Failed`, or `Cancelled`. |
| `progress(fraction)` | How far along it is, from `0.0` to `1.0`, or `None` for a busy bar. |
| `pausable(false)` | A running job offers no Pause: for work that can't stop halfway, such as a build. |
| `retryable(false)` | A failed or cancelled job offers no Retry. |

Its fields (`title`, `detail`, `icon`, `state`, `progress`, `speed`, `remaining`, `reason`, `pausable`, `retryable`) can be read, and changed with `ActivityModel::update`.

## The model

`ActivityModel` is `Clone`, `Send`, and `Sync`; every clone is the same model.

| Method | What it does |
|---|---|
| `connect(sender)` | Gives it the engine's `Sender` (`Engine::sender`). A change on any thread then wakes the run loop; many changes in one frame wake it once. |
| `add(job)` | Adds a job at the end of its group, and returns its `JobId`. |
| `set_progress(id, progress, speed, remaining)` | Reports how far a job is: a fraction or `None` for busy, the speed as text such as `4.2 MB/s`, and the time left as a `Duration`. |
| `set_state(id, state)` | Moves a job to another state, and so, perhaps, to another group. |
| `fail(id, reason)` | Marks a job failed, with the reason its row shows. |
| `update(id, change)` | Changes any of a job's fields in a closure, under the model's lock. |
| `remove(id)` / `clear(group)` | Removes a job, or the finished jobs of the Done or Failed group. |
| `get(id)` / `ids()` / `len()` / `is_empty()` | A copy of a job, and the jobs there are. |
| `take_request(id)` | The request a button made of a job, once; a newer request replaces one not yet taken. |

Without `connect`, the list still sees changes on each animation tick while a job is unfinished, and whenever it gets an event. A job added while every job is finished then shows at the list's next event: call `request_animation` on the list to give it one.

## Groups and buttons

| Group | States | Buttons on a row | Header |
|---|---|---|---|
| **Running** | running, paused | Pause and Cancel while running (no Pause if not pausable); Resume and Cancel while paused | the title and count |
| **Waiting** | waiting | Cancel | the title and count |
| **Done** | done, cancelled | Retry on a cancelled job (if retryable) | **Clear** |
| **Failed** | failed | Retry (if retryable) | **Clear** |

An empty group is not shown. A running row shows its speed and time left at the right of the detail line, such as `4.2 MB/s · 2 min left`; other rows show their state there. A failed row shows `Failed:` and its reason, in bold after a filled square, in place of the progress bar.

**Clear** removes the group's rows from the model and posts `RowsCleared`.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a row | Selects it. |
| Click a button | Inverts it while held; released over it, asks for its request. |
| Wheel, scroll bar | Scrolls the rows. |
| Up, Down, Home, End, PageUp, PageDown | Select a row, scrolling it into view. |
| Space | Pauses the selected job, or resumes it if paused. |
| Delete | Cancels the selected job. |
| Return | Retries the selected job. |

A key asks only for what the row's buttons offer. Every request is left in the model for `take_request`, and posted as `JobRequested`.

## Live updates

The list keeps a copy of the rows it shows, taken only when the model changed, and draws only the rows in view, so a thousand rows updating together stay smooth. While any job is unfinished, the list asks for animation ticks: they move the busy bars and let it see changes made without a sender.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `JobRequested { id, job, request }` | A row's Pause, Resume, Cancel, or Retry button was clicked, or its key pressed | `on_job_request(id, \|state, ui, id, job, request\| ..)` |
| `RowsCleared { id, group, jobs }` | A group's Clear button removed its finished rows from the model | `on_custom::<RowsCleared, _>` |

Both are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `on_job_request` comes from the `ActivityListCallbacks` trait, implemented for `Engine`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Activity List**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the Firefox and Chrome download managers, the macOS Finder copy window, the Windows file-copy dialog's details, FileZilla's transfer queue, KDE's notification job tracker. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
