---
sidebar_position: 0.8
title: "The 60-second test"
description: "The Visual Basic loop as a test: from a new project to a running click in under a minute, how the test in chassis/tests/sixty_seconds.rs times each stage, and the frictions it found."
---

# The 60-second test

What made Visual Basic and Delphi feel magical was one loop: drop a button, double-click it, type one line, press F5, and it runs. Chassis has every piece of that loop. This page writes the loop down as a test, so the loop stays fast and obvious as Chassis changes.

## The loop

**New project → drop a label and a button → double-click the button → type one line that sets the label's text → F5 → the window runs and the click works.** No terminal is used.

```mermaid
flowchart LR
  A["1. Create<br/>File → New"] --> B["2. Place<br/>drag Label, drag Button"]
  B --> C["3. Handler<br/>double-click Button, type one line"]
  C --> D["4. F5<br/>save, wire, build"]
  D --> E["5. Run<br/>click Button, label says Hello"]
```

| Stage | What happens | Counts toward the 60 seconds |
|---|---|---|
| Create | A new project is made and opened with an empty form. | Yes |
| Place | A Label and a Button are dragged from the palette onto the form. | Yes |
| Handler | A double-click on the Button creates `on_button1_clicked`; one line is typed in its body. | Yes |
| F5 | The key is pressed; Chassis saves, writes the wiring, and starts Cargo. | Yes |
| Build | Cargo compiles the project. | No: reported apart |
| Run | The application starts and the click changes the label. | No: reported apart |

## The test

`chassis/tests/sixty_seconds.rs` performs the loop in the window, headless, with real input events (mouse drags, a double-click, typed text, F5) and the command catalog. It then builds the generated project with Cargo, runs it, clicks the button in the running application, and checks that the label says `Hello`.

- **The user's steps** are create, place, handler, and the F5 press. A headless test types instantly, so each stage's time is the time the window needed to answer (measured) plus the time a person needs for the action (modelled: 8 s to make a project, 3 s per drag, 1 s per double-click, 0.2 s per key, 1 s for F5). Together they must stay **under 60 seconds**.
- **The build** is reported apart. A first build compiles Pushrod and may take minutes; it is cached in the workspace's `target` folder, which CI caches. Later builds take seconds.
- **The run** uses a headless `main` in place of the call that opens the SDL window, because CI has no display. It dispatches the same mouse events a click produces, then prints the label.

Run it, and read the times of each stage, with:

```text
cargo test -p pushrod-chassis --test sixty_seconds -- --nocapture
```

In CI the same table is added to the job summary. An example:

| Stage | Counts toward the 60 seconds | Window (s) | Person (s) |
|---|---|---|---|
| create | yes | 0.22 | 8.00 |
| place | yes | 0.01 | 6.00 |
| handler | yes | 0.01 | 27.40 |
| F5 | yes | 0.14 | 1.00 |
| build | no, reported apart | 4.71 | 0.00 |
| run | no, reported apart | 0.20 | 0.00 |

The user's steps: 42.8 s of 60 s.

## Frictions found

Each friction is its own issue, labelled `usability`.

| Friction | Issue |
|---|---|
| A handler cannot reach another widget by name: `AppState` is empty and the form handle is dropped after wiring, so `label.set_text(...)` cannot be typed as written. The typed line is long because it looks the label up and spells out the `Text` type. | [#770](https://github.com/KenSuenobu/rust-pushrod/issues/770) |
| `Text::set_text` takes a `String`, so `label.set_text("Hello")` does not compile. | [#771](https://github.com/KenSuenobu/rust-pushrod/issues/771) |
| The first F5 build compiles Pushrod and takes minutes, with nothing saying it is a one-time cost. | [#772](https://github.com/KenSuenobu/rust-pushrod/issues/772) |

The typed line is the biggest part of the budget today. When #770 and #771 are fixed, the line shrinks and the test's `HANDLER_LINE` changes with it.

## See also

- [Getting started](./getting-started.md)
- [Events and code](./events-and-code.md)
