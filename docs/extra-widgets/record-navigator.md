# Record navigator: widget roadmap

> **Issue:** [#779](https://github.com/KenSuenobu/rust-pushrod/issues/779) (extra-widgets 7.5) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** S
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/record-navigator.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

First, previous, next, last, add, delete, save and cancel for a data source, as Delphi's data navigator did.

Forms bound to data (Chassis v3 14.4) need a standard way to move between records and save or cancel edits.

*Ideas from:* Delphi's TDBNavigator and Lazarus's DBNavigator, the record buttons of Microsoft Access forms, Visual Basic's Data control, the navigation bar of Qt's data-widget-mapper examples. Names, look, and behavior are Pushrod's own.

## What it does

`RecordNavigator` is a bar of eight glyph buttons in two joined groups: **First**, **Previous**, **Next**, and **Last**, then **Add**, **Delete**, **Save**, and **Cancel**. Each has a tooltip that names it.

The bar holds no records. It shows a `RecordSource`, a trait of two methods that any data model implements (Chassis's data sources implement it): `allows(command)` says whether a `RecordCommand` can run now, and `run(command)` does it. The bar enables each button from `allows`: a source returns `false` for First and Previous at the first record, for Next and Last at the last, and for Save and Cancel while no edit is pending. A dimmed button does nothing.

A click, or Space or Return on the outlined button, calls `run` on the source and posts `RecordCommanded`. The bar reads the source on every event and after each command; `refresh()` follows changes made any other way. Left, Right, Home, and End move the outline over the enabled buttons.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.5: Record navigator](../mockups/xw-7.5-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and glyphs; inverted when pressed, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `RecordCommanded { id, command }` | A button ran its command on the source | `on_record_command(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Buttons enable and disable from the model's state
- [x] Each button calls the model

## Depends on

Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)). None otherwise; Chassis v3 14.4 uses it.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/record_navigator.rs (new)`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
