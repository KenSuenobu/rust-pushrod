# Activity list (jobs with progress): widget roadmap

> **Issue:** [#777](https://github.com/KenSuenobu/rust-pushrod/issues/777) (extra-widgets 7.3) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/activity-list.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Rows of running jobs, each with progress, speed, time left, and pause, cancel and retry.

Transfer queues, file operations and builds all need a list of jobs with live progress, and each app would build its own.

*Ideas from:* the Firefox and Chrome download managers, the macOS Finder copy window, the Windows file-copy dialog's details, FileZilla's transfer queue, KDE's notification job tracker. Names, look, and behavior are Pushrod's own.

## What it does

`ActivityList` shows the jobs of an `ActivityModel`. A `Job` has an optional icon, a title, a detail line, a progress (a fraction, or `None` for busy), a speed, the time left, and, once failed, a reason. Its `JobState` is waiting, running, paused, done, failed, or cancelled.

Rows are grouped by state under headers: **Running** (with paused jobs), **Waiting**, **Done** (with cancelled jobs), and **Failed**; an empty group is not shown. Each row offers the buttons its job allows: **Pause** and **Cancel** while running, **Resume** and **Cancel** while paused, **Cancel** while waiting, and **Retry** once failed or cancelled. A job made with `pausable(false)` has no Pause, and one made with `retryable(false)` has no Retry. A failed row shows its reason in place of the progress bar. The **Done** and **Failed** headers have a **Clear** button that removes their rows from the model.

The model is shared: it is `Clone`, `Send`, and `Sync`, and the application updates it from any thread. `ActivityModel::connect` gives it the engine's `Sender` (the background-work bridge), so a change made on another thread wakes the run loop and the list redraws; many changes in one frame wake it once. While any job is unfinished the list also checks the model on each animation tick, which moves the busy bars.

A button never changes a job itself: it reaches the application's model as a request, which a worker reads with `ActivityModel::take_request`, and as a `JobRequested` event for callbacks on the UI thread. The application then changes the job's state.

The list keeps a copy of the rows it shows, taken only when the model changed, and draws only the rows in view, so 1,000 rows updating at once stay smooth. With the keyboard, Up, Down, Home, End, PageUp, and PageDown select a row; Space pauses or resumes it, Delete cancels it, and Return retries it.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.3: Activity list (jobs with progress)](../mockups/xw-7.3-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `JobRequested { id, job, request }` | A row's Pause, Resume, Cancel, or Retry button is clicked, or its key pressed | `on_job_request(id, ..)` |
| `RowsCleared { id, group, jobs }` | A group's Clear button removed its finished rows | `on_custom::<RowsCleared, _>` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- composite parts the application can retrieve and modify ([Pushrod 5.2](https://github.com/KenSuenobu/rust-pushrod/issues/57))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] 1,000 rows update live without stutter
- [x] Each button reaches the app's job model
- [x] Failed jobs show their reason and offer Retry

## Depends on

Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)). Pushrod's `Sender` carries the model's changes from other threads.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/activity_list.rs (new)`, with the model in `activity_list/model.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
