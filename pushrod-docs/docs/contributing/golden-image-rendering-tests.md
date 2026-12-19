---
sidebar_position: 2
title: Golden-image rendering tests
---

# Golden-image rendering tests

Every widget, in every visual state that changes how it looks, is painted automatically and
compared with a reference PNG (a *golden*). So are the main screens of the
[reference application](../guides/reference-application.md). A change that alters how a widget
draws fails the test until the golden is reviewed and updated.

## How it works

The harness is [`pushrod-sdl2/tests/visual.rs`](https://github.com/KenSuenobu/rust-pushrod/blob/main/pushrod-sdl2/tests/visual.rs)
for the widgets and [`pushrod-sdl2/tests/contacts.rs`](https://github.com/KenSuenobu/rust-pushrod/blob/main/pushrod-sdl2/tests/contacts.rs)
for the reference application's screens; both compare images with `tests/support/golden.rs`.
They live in the SDL backend crate because the core crate has no SDL dependency.

The same goldens are the check that both [backends](../platforms/backends.md#sdl2-or-sdl3) draw the
same pixels: `pushrod-sdl3/tests/visual.rs` and `contacts.rs` draw the same cases with SDL3 and compare
them with the same files. The cases are in `pushrod-sdl2/tests/support/cases.rs`, and nothing in the
comparison depends on SDL. A golden is never made for one backend only.

```mermaid
flowchart LR
    A[Widget in a state] --> P{Has parts?}
    P -- no --> B[paint, then the state overlay]
    P -- yes --> W[WidgetCache and the SDL backend draw it and its parts]
    B --> C[Read pixels]
    W --> C
    C --> D{Same as tests/golden PNG?}
    D -- yes --> E[Pass]
    D -- no --> F[Write actual, expected, diff PNGs]
    F --> G[CI uploads golden-diff artifact]
```

- A widget is drawn as the engine draws it: its `paint`, then `paint::state_overlay`, which adds
  the focus outline, the disabled dither, and the indeterminate bar. A composite (scroll bar,
  list view, table view, tab view) is drawn through a `WidgetCache` and the SDL backend, so its
  parts appear.
- A golden that is pixel-identical to an earlier one fails the test, because it could not catch a
  change to the look it is named after. The few expected cases are listed in `SAME_LOOK`.
- The **software renderer** is used for the tests only, because it is deterministic. Applications
  draw on the GPU.
- Tests run on SDL's `dummy` video driver. CI runs them under Xvfb with `SDL_VIDEODRIVER=x11`.
- A pixel matches when every channel is within 3 of the golden. A widget passes when at most 0.2%
  of its pixels differ by more.
- Goldens are in `pushrod-sdl2/tests/golden/`, named `<widget>-<state>.png`, for example
  `button-pressed.png`. The reference application's screens are whole windows, drawn by the
  `Sdl2Backend` with `SDL_RENDER_DRIVER=software`, named `contacts-<screen>.png`.

## Run them

Text antialiasing differs between platforms, so the comparison only runs when asked for:

```bash
PUSHROD_GOLDEN=1 cargo test -p pushrod-sdl2 --test visual --test contacts
PUSHROD_GOLDEN=1 cargo test -p pushrod-sdl3 --test visual --test contacts
```

A plain `cargo test` skips the comparison (the tolerance helpers are still tested).

To compare with goldens somewhere else, such as images one backend just drew, name their directory in
`PUSHROD_GOLDEN_DIR`.

## The showcase tour

Every page of [The Pushrod Showcase](../guides/showcase.md) has a golden too, in
`pushrod-showcase/tests/golden/showcase-<page>.png`. Compare with
`cargo run -p pushrod-showcase -- --tour` and rewrite with
`cargo run -p pushrod-showcase -- --tour --update-golden`. The same tolerance applies, and a mismatch
writes the same three files to the same directory, so the **golden** job's artifact holds both. Add
`--no-default-features --features sdl3` before the `--` to tour it on SDL3.

## The code editor

The [code editor](../chassis/code-editor.md#tests-and-golden-images) has its own goldens, one per
mockup state, in `chassis-code-editor/tests/golden/code-editor-<state>.png`. Its test reuses this
harness:

```bash
PUSHROD_GOLDEN=1 cargo test -p chassis-code-editor --test golden
UPDATE_GOLDEN=1 cargo test -p chassis-code-editor --test golden
```

## Chassis's screens

The designer, the events menu, and the code view of Chassis have whole-window goldens in
`chassis/tests/golden/`, compared by the same harness. See [Testing](testing.md#chassis).

## Update the goldens

After an intended change to how a widget looks, regenerate, then **look at the changed PNGs**
before committing them:

```bash
UPDATE_GOLDEN=1 cargo test -p pushrod-sdl2 --test visual --test contacts
git diff --stat pushrod-sdl2/tests/golden
```

Generate goldens on the platform CI uses (Linux under Xvfb: `xvfb-run -a` with
`SDL_VIDEODRIVER=x11`), or download the `actual` images from the failed CI run.

## When a comparison fails

A mismatch writes three files per widget to `target/golden-diff/` (or the directory in
`PUSHROD_GOLDEN_DIFF_DIR`):

| File | Shows |
|---|---|
| `<name>.actual.png` | What was rendered |
| `<name>.expected.png` | The golden |
| `<name>.diff.png` | Red where the images differ |

In CI, the **golden** job uploads that directory as the `golden-diff` artifact when it fails.

## Add a widget or state

Add a `case(...)` line to `cases()` in `tests/support/cases.rs` with a new name, or a `composite(...)` line for
a widget with parts, then run the update command above. The state you give is added to the
widget's own. Use the widget's builder methods and a `VisualState` flag (`HOVERED`, `PRESSED`,
`FOCUSED`, `DISABLED`, `CHECKED`, `INDETERMINATE`); use fictional placeholder text only.

To cover another screen of the reference application, add a `Screen` to
`examples/contacts/window.rs` (its name, its window size, and how `act_out` reaches it with clicks
and keys), then run the update command.
