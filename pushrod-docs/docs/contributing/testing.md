---
sidebar_position: 8
title: Testing
description: How Pushrod and Chassis are tested, how to run the tests, and how to update Chassis's golden images.
---

# Testing

`cargo test --workspace` runs every test that needs no display, for every crate. The
[CI](ci.md) page lists what runs on each pull request.

| What is tested | How | Where to read more |
|---|---|---|
| Logic and behavior | Unit and integration tests on the headless backend | This page |
| How widgets look | Golden images | [Golden-image rendering tests](golden-image-rendering-tests.md) |
| Guarantees of the specifications | Conformance tests | [Specifications](specs.md) |
| Unexpected input | Fuzzing and property tests | [Fuzzing and property tests](fuzzing.md) |

## Chassis

[Chassis](../chassis/overview.md) is tested in three layers, all in `chassis/tests/`:

```mermaid
flowchart TB
    core[Core: project model, code generation, chassis generate] --> rust[Rust job: Linux, macOS, Windows]
    ops[Designer operations through Engine::dispatch, headless backend] --> rust
    golden[Golden images of the main screens, SDL software renderer] --> job[Golden job: Ubuntu with Xvfb]
    golden -->|driven and checked, not compared| rust
```

| Layer | Checks | Tests |
|---|---|---|
| **Core** | The project model, the code generation rules, and what `chassis generate` and `chassis check` write and report | `project.rs`, `io.rs`, `codegen.rs`, `wiring.rs`, `cli.rs`, and others |
| **Designer operations** | Selecting, placing, snapping, undo, the context menu, the inspector, and the rest, with mouse and key events sent to `Engine::dispatch` | `selection.rs`, `placement.rs`, `snap.rs`, `history.rs`, `context_menu.rs`, `events_tab.rs`, and others |
| **Golden images** | What the main screens look like | `golden.rs` |

Run them all, or one file:

```bash
cargo test -p pushrod-chassis
cargo test -p pushrod-chassis --test selection
```

### Golden images of the main screens

The headless backend draws no pixels, so a screen that is drawn wrong passes the first two
layers. `chassis/tests/golden.rs` opens the mockups' fictional sample project in the real window
and goes through its main screens with the mouse. Each whole window is compared with a PNG in
`chassis/tests/golden/`:

| Golden | Mockup | Reached by |
|---|---|---|
| `chassis-designer.png` | `docs/mockups/chassis-1.png` | Clicking the OK button |
| `chassis-events-menu.png` | `docs/mockups/chassis-3.png` | Right-clicking it and pointing at `FocusGained` |
| `chassis-code-view.png` | `docs/mockups/chassis-4.png` | Choosing `FocusGained`, which adds its handler |

![The events menu golden: ContactDialog on the design surface with its OK button selected, and over it the EVENTS menu, with a mark and on_ok_button_clicked beside Clicked and FocusGained highlighted](/img/screenshots/chassis-events-menu.png)

Text is drawn differently on each platform, so a plain `cargo test` goes through the screens but
does not compare them. Ask for the comparison, on Linux under Xvfb as CI does:

```bash
SDL_VIDEODRIVER=x11 PUSHROD_GOLDEN=1 xvfb-run -a cargo test -p pushrod-chassis --test golden
```

A mismatch writes the actual, expected, and diff images to `target/golden-diff/`; in CI they are
in the `golden-diff` artifact. The tolerance is the one of
[every other golden](golden-image-rendering-tests.md#how-it-works).

After an intended change to a screen, rewrite the goldens, then **look at each changed PNG and
compare it with its mockup** before committing it:

```bash
SDL_VIDEODRIVER=x11 UPDATE_GOLDEN=1 xvfb-run -a cargo test -p pushrod-chassis --test golden
git diff --stat chassis/tests/golden
```

The code editor's font is the system's: install DejaVu Sans Mono (`fonts-dejavu-core` on Ubuntu)
so the code view matches CI's.

### Add a screen

1. In `the_main_screens_match_their_goldens`, reach the screen with `click` and `point_at`.
2. Assert the state it should be in, so plain `cargo test` checks it too.
3. Push its name and `window.pixels(name)` to `screens`, then run the update command above.

The sample project is in `chassis/examples/sample/mod.rs`, shared with the `screenshot` example
that takes the documentation's screenshots. Use fictional data only.

### The tutorial

`chassis/tests/tutorial.rs` follows the [getting-started tutorial](../chassis/getting-started.md#tutorial-build-a-page-of-the-showcase) with the mouse and the keyboard, and checks that:

- the form it builds has the same widgets, with the same properties, as the Showcase's Button page;
- its handlers are saved and wired;
- the page's table and code give the values the test used.

The steps are in `chassis/examples/tutorial/mod.rs`, which the `screenshot` example also uses for the tutorial's pictures. If you change the Showcase's Button page or the tutorial, change the steps and the page together, then retake the pictures:

```bash
cargo test -p pushrod-chassis --test tutorial
cargo run -p pushrod-chassis --example screenshot -- chassis-tutorial-design.png --tutorial design
```
