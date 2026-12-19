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
