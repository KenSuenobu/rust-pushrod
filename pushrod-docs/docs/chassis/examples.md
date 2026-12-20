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
