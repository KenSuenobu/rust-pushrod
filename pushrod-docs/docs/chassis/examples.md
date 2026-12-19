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
