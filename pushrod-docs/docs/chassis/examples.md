---
sidebar_position: 0.8
title: Example projects
description: Small, complete applications built with Chassis in examples/chassis/, each with its resource file, handlers, generated code, tests, and golden screenshot. Starts with the Temperature converter.
---

# Example projects

`examples/chassis/` holds small applications built entirely in Chassis. Each is a project you can open in Chassis, build, run, and read. Each folder has a `README.md` that lists the Chassis and Pushrod features it exercises, a scripted test that drives it through `Engine::dispatch` on the headless backend, and a golden screenshot.

For a large project, see [the Chassis Showcase](./sample-project.md).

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
