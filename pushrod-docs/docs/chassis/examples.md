---
sidebar_position: 0.8
title: Example projects
description: The example projects built with Chassis in examples/chassis, what each exercises, and how CI checks them.
---

# Example projects

`examples/chassis/` holds small applications built with Chassis, for you to learn from and to test against. Each one has its resource file, handler files, generated code, and a README that lists the Chassis and Pushrod features it exercises. All data is fictional.

## Hello, Chassis

`examples/chassis/hello/` is the smallest Chassis application: one form, `Main`, with a greeting label, a label that shows the click count, and a **Click Me** button.

```mermaid
flowchart LR
    A[Click Me clicked] --> B[on_click_me_clicked]
    B --> C[AppState.clicks + 1]
    B --> D[count label: Clicked n times]
```

| | |
|---|---|
| Form | `Main` |
| String | `GREETING`, the greeting label's text |
| Handler | `on_click_me_clicked`, in `src/forms/main.rs` |

Run it with `cargo run -p chassis-hello`, or open `examples/chassis/hello/Cargo.toml` in Chassis and press **F5**.

It exercises creating a project, dropping widgets, editing properties, the default handler for a button, a string resource by ID, `chassis generate`, and Run.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-hello`. The test clicks the button through `Engine::dispatch` on the headless backend and reads the label.

## Stopwatch

`examples/chassis/stopwatch/` is a stopwatch: a large time label, a progress bar for the current minute, **Start/Stop**, **Lap**, and **Reset** buttons, and labels for the last five laps.

```mermaid
flowchart LR
    T[timer, every 10 ms] --> K[on_tick]
    S[Start/Stop clicked] --> A[on_start_stop_clicked]
    L[Lap clicked] --> B[on_lap_clicked]
    R[Reset clicked] --> C[on_reset_clicked]
    K --> F[refresh]
    A --> F
    B --> F
    C --> F
    F --> W[time, progress bar, captions, enabled buttons, lap labels]
```

| | |
|---|---|
| Form | `Main` |
| Strings | `START`, `STOP`, `LAP`, `RESET`, the button captions |
| Handlers | `on_start_stop_clicked`, `on_lap_clicked`, `on_reset_clicked`, in `src/forms/main.rs`; `on_tick`, in `src/timer.rs` |

Buttons are enabled by state: **Lap** only while the stopwatch runs, **Reset** only while it is stopped and has counted time or has laps. The progress bar shows the seconds into the current minute and starts over at each minute. A lap is the time since the previous lap.

Run it with `cargo run -p chassis-stopwatch`, or open `examples/chassis/stopwatch/Cargo.toml` in Chassis and press **F5**.

It exercises a repeating timer (`Engine::on_timer`), `ProgressBar`, enabling and disabling buttons, string resources by ID, and a list of labels updated from state.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-stopwatch`. The test clicks the buttons through `Engine::dispatch` and drives the timer through `Engine::advance` on the headless backend.
