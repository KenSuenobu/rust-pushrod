---
sidebar_position: 0.8
title: Example projects
description: The example projects built with Chassis in examples/chassis, what each exercises, and how CI checks them.
---

# Example projects

`examples/chassis/` holds small applications built with Chassis, for you to learn from and to test against. Each one has its resource file, handler files, generated code, and a README that lists the Chassis and Pushrod features it exercises. All data is fictional.

For a large project, see [the Chassis Showcase](./sample-project.md).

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

## Temperature converter

`examples/chassis/temperature/`: two linked fields that convert between Celsius and Fahrenheit as you type.

![The Temperature converter: Celsius 21.5, Fahrenheit 70.7, and a slider from -40 to 100](/img/screenshots/chassis-example-temperature.png)

**Open, build, and run it**

1. **Choose File ▸ Open** in Chassis and pick the folder `examples/chassis/temperature`, then **press F5**.
2. Or, from the repository's root, run `cargo run -p chassis-example-temperature`.

**Try it**

- **Type `100` in Celsius**: Fahrenheit shows `212.0` and the slider goes to its right end.
- **Type `-40` in Fahrenheit**: Celsius shows `-40.0` and the slider goes to its left end.
- **Drag the slider**: both fields follow.
- **Type `warm`**: the note under the slider says `Enter a number, like 21.5`.

### How it is built

The window is the form `MAIN`: a Form layout with a **Celsius** row and a **Fahrenheit** row, a slider from -40 to 100 with its two end labels, and a note label. The widgets the code needs have names (`CELSIUS`, `FAHRENHEIT`, `SLIDER`, `NOTE`), and the strings `CELSIUS_LABEL`, `FAHRENHEIT_LABEL`, and `INVALID_NUMBER` are in the resource file.

| Event | Handler (`src/forms/main.rs`) | What it does |
|---|---|---|
| `TextChanged` on `CELSIUS` | `on_celsius_text_changed` | Shows Fahrenheit and moves the slider |
| `TextChanged` on `FAHRENHEIT` | `on_fahrenheit_text_changed` | Shows Celsius and moves the slider |
| `ValueChanged` on `SLIDER` | `on_slider_value_changed` | Shows both fields |

```mermaid
flowchart LR
    C["Celsius field"] -- "TextChanged" --> HC["on_celsius_text_changed"]
    F["Fahrenheit field"] -- "TextChanged" --> HF["on_fahrenheit_text_changed"]
    S["Slider"] -- "ValueChanged" --> HS["on_slider_value_changed"]
    HC -- "set_text, set_value" --> F
    HC --> S
    HF -- "set_text, set_value" --> C
    HF --> S
    HS -- "set_text" --> C
    HS --> F
```

The handlers never loop: `TextField::set_text` and `Slider::set_value` change what a widget shows without emitting an event, so writing the other two widgets does not call their handlers. Text that is not a number (including an empty field) leaves the other widgets as they are; a non-empty one shows the `INVALID_NUMBER` string in the note.

### Tests

- A scripted test in `tests/script.rs` types into the fields and clicks the slider through `Engine::dispatch` on the headless backend.
- `chassis check` runs as a test, and in CI after `chassis generate`, which must leave `src/generated/` unchanged.
- A golden screenshot, `golden/temperature.png`, is compared where `PUSHROD_GOLDEN=1` is set.

## Tip calculator

`examples/chassis/tip-calculator/` takes a bill, a tip percentage, and a number of people, and shows the tip, the total, and each person's share. One form, `Main`: a **Column** holds a **Row** (the bill), a **Row** of two group boxes (**Tip**, a radio group of 10%, 15%, 20% and Custom, and **Split**, a slider for the number of people), a divider, and a **Row** of results. A **Spacer** keeps the bill row's label and field at the left. Checking **Custom** shows a second slider for the percentage; it is hidden otherwise, so the window matches the mockup.

```mermaid
flowchart LR
    A[Bill edited] --> D[refresh]
    B[Radio button checked] --> D
    C[Slider moved] --> D
    D --> E[calculate: tip, total, each]
    E --> F[format_amount with CURRENCY_FORMAT]
    F --> G[result labels]
```

| | |
|---|---|
| Form | `Main` |
| Strings | `BILL_LABEL`, `TIP_TITLE`, `SPLIT_TITLE`, `TIP_NAME`, `TOTAL_NAME`, `EACH_NAME`, and the formats `CURRENCY_FORMAT`, `PEOPLE_FORMAT`, `CUSTOM_FORMAT` |
| Handlers | `on_bill_field_text_changed`, `on_tip_10_toggled`, `on_tip_15_toggled`, `on_tip_20_toggled`, `on_tip_custom_toggled`, `on_people_slider_value_changed`, `on_custom_slider_value_changed`, in `src/forms/main.rs` |

Run it with `cargo run -p chassis-tip-calculator`, or open `examples/chassis/tip-calculator/Cargo.toml` in Chassis and press **F5**. With the starting values (a bill of 48.60, 20%, 3 people) the results are 9.72, 58.32, and 19.44.

It exercises radio groups, sliders, group boxes, Column and Row layouts with a Spacer, number formatting from a string resource, and value, toggle and text handlers.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-tip-calculator`. The test checks the arithmetic, then checks radio buttons, sliders and edits of the bill through `Engine::dispatch` on the headless backend and reads the result labels.

## Settings dialog

`examples/chassis/settings-dialog/` is a classic preferences dialog. The `Main` form has a **Settings** button that opens the `Settings` form as a modal dialog: **General** (two check boxes, the second one mixed), **Appearance** (a Small, Medium, Large radio group and a Line spacing slider), and **OK**, **Cancel**, and **Apply**.

```mermaid
flowchart LR
    A[Settings clicked] --> B[on_settings_clicked]
    B --> C[dialog shows AppState.settings]
    C --> D{button}
    D -->|Apply| E[on_apply_clicked: copy values]
    D -->|OK| F[on_ok_clicked: copy values, close]
    D -->|Cancel or Escape| G[close, discard]
```

| | |
|---|---|
| Forms | `Main`, `Settings` |
| Strings | One for every label |
| Handlers | `on_settings_clicked` in `src/forms/main.rs`; `on_ok_clicked` and `on_apply_clicked` in `src/forms/settings.rs` |

Run it with `cargo run -p chassis-settings-dialog`, or open `examples/chassis/settings-dialog/Cargo.toml` in Chassis and press **F5**.

It exercises modal dialogs, default and cancel buttons, check boxes (including the mixed state), radio groups in group boxes, a slider, string resources, and keyboard navigation and Tab order.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-settings-dialog`. The test opens the dialog, changes values, and presses the buttons and keys through `Engine::dispatch` on the headless backend.

## Image viewer

`examples/chassis/image-viewer/` browses a set of pictures stored in the resource file. One form, `Main`, has a toolbar row with **Previous**, **Next**, and a caption label, and the picture below it in a scrollable container.

```mermaid
flowchart LR
    A[Next clicked, or N] --> B[on_next_clicked]
    C[Previous clicked, or P] --> D[on_previous_clicked]
    B --> E[step through ids::images]
    D --> E
    E --> F[image widget: new picture]
    E --> G[container: content size, scroll to top]
    E --> H[caption: string resource and place in set]
```

| | |
|---|---|
| Form | `Main` |
| Images | `HILLS`, `STREET`, `HARBOR` (600 by 520, 600 by 640, and 640 by 480 pixels, drawn for the project, so they carry no license) |
| Strings | `CAPTION_HILLS`, `CAPTION_STREET`, `CAPTION_HARBOR` |
| Handlers | `on_previous_clicked` and `on_next_clicked`, in `src/forms/main.rs` |
| Keys | **P** for Previous, **N** for Next |

Run it with `cargo run -p chassis-image-viewer`, or open `examples/chassis/image-viewer/Cargo.toml` in Chassis and press **F5**.

It exercises image resources by ID, string resources by ID, the `Image` widget, a scrollable `Container` for large images, and Previous and Next with keyboard shortcuts. The handlers step through `ids::images` in order and go round at either end. A `Container` is built in code, not on a form, so the form holds a black panel, `VIEWPORT`, and `app::build` puts the container inside it.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-image-viewer`. The test clicks **Previous** and **Next**, and presses **P** and **N**, through `Engine::dispatch` on the headless backend, and reads the caption, the picture shown, and the container's scroll position.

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

## Quiz

`examples/chassis/quiz/` is a short multiple-choice quiz whose questions live in the resource file. One form, `Main`, holds the question number, a progress bar, the question, four answer radio buttons, and a **Next** button.

```mermaid
flowchart LR
    A[Next clicked] --> B{Answer chosen?}
    B -- no --> C[nothing happens]
    B -- yes --> D[score the answer]
    D --> E{Last question?}
    E -- no --> F[next question, progress bar moves]
    E -- yes --> G[score alert]
    G --> H[Play again: start over]
```

| | |
|---|---|
| Form | `Main` |
| File | `QUESTIONS`, one question per line: `question\|correct\|answer 1\|answer 2\|answer 3\|answer 4` |
| Strings | `NEXT`, `FINISH`, `PROGRESS`, `SCORE_TITLE`, `SCORE_MESSAGE`, `PLAY_AGAIN` |
| Handler | `on_next_clicked`, in `src/forms/main.rs` |

Run it with `cargo run -p chassis-quiz`, or open `examples/chassis/quiz/Cargo.toml` in Chassis and press **F5**.

It exercises strings and a file resource loaded by ID, answers re-labeled and cleared for each question, a progress bar, and an alert at the end.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-quiz`. The test answers every question through `Engine::dispatch` on the headless backend and checks the score alert.

## Dice roller

`examples/chassis/dice/` rolls one to four dice. The form `Main` has a **Roll** button, a slider for the number of dice, a Row of die faces, and the total. The faces are the icon resources `DIE_1` to `DIE_6`.

```mermaid
flowchart LR
    A[Slider moved] --> B[on_dice_value_changed]
    B --> C[show or hide faces in the Row]
    D[Roll clicked] --> E[on_roll_clicked]
    E --> F[pick faces, swap icons, update total]
```

| | |
|---|---|
| Form | `Main` |
| Icons | `DIE_1` to `DIE_6`, the six faces |
| Handlers | `on_roll_clicked` and `on_dice_value_changed`, in `src/forms/main.rs` |

Run it with `cargo run -p chassis-dice`, or open `examples/chassis/dice/Cargo.toml` in Chassis and press **F5**.

It exercises icon resources by ID, the `Icon`, `Slider`, and `Button` widgets, a Row layout that skips hidden children, and the `on_click` and `on_value_change` handlers. `cargo test -p chassis-dice` drives it through `Engine::dispatch`.

### How CI checks it

CI regenerates the project with `chassis generate`, fails if `src/generated/` changed, runs `chassis check`, then runs `cargo test -p chassis-dice`. The test slides the slider and clicks Roll through `Engine::dispatch` on the headless backend and reads the labels and icons.
