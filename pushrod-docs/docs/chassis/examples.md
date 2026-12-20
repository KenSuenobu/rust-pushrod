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
