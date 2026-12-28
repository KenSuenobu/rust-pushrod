# Dock layout: tabbed panes that can be rearranged and pulled out: widget roadmap

> **Issue:** [#476](https://github.com/KenSuenobu/rust-pushrod/issues/476) (extra-widgets 5.5) · **Epic 5:** Panels and navigation · **Milestone:** Extra widgets 3: specialized views and assistants · **Size:** L
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/dock-layout.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Tabbed panes around a central area that users can move to any side, group, or float in their own window.

Tool-heavy applications (editors, IDEs, analysis tools) need panes users can arrange: group them as tabs, move them to another side, or pull one out into its own window. Split views and drawers can't be rearranged by the user.

*Ideas from:* Qt dock widgets, Visual Studio and JetBrains tool windows, Delphi docking. Names and behavior are Pushrod's own.

## What it does

`DockLayout` holds tabbed pane groups on any side or in the center (tabs from document tabs, 5.4). Dragging a tab shows drop guides (center, left, right, top, bottom) and a dithered preview of where it will land; dropping outside the window floats it in its own window (Pushrod 1.16). Panes can be closed, hidden, and restored from a menu; the layout is saved and restored (Pushrod 1.32, #467), keyed by pane names; Ctrl+Tab cycles panes and every pane can be reached and moved with the keyboard.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![5.5: Dock layout: tabbed panes that can be rearranged and pulled out](../mockups/xw-5.5-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PaneMoved { id, pane, to }` | A pane is dropped in a new place | `on_pane_move(id, ..)` |
| `PaneFloated { id, pane }` | A pane is pulled out | `on_pane_float(id, ..)` |
| `PaneClosed { id, pane }` | A pane is closed | `on_pane_close(id, ..)` |
| `DockPreview { id, target }` | While dragging over a drop guide | (none) |
| `PaneActivated { id, pane }` | A pane is chosen: its tab is clicked, or the keyboard reaches it | (none) |
| `PaneHidden { id, pane }` | A pane is hidden from the menu | (none) |
| `PaneRestored { id, pane }` | A hidden pane is shown again from the menu | (none) |

A floated pane is shown in a frame the layout draws itself, above the window's other widgets, so floating works on every backend. A widget cannot open an operating-system window: only an application callback can (`ui.app().open_window`), and a window has its own engine and widgets. An application that wants the pane in a window of its own opens it in `on_pane_float`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- composite parts the application can retrieve and modify ([Pushrod 5.2](https://github.com/KenSuenobu/rust-pushrod/issues/57))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] Tab, move, and float panes
- [x] Drop guides and dithered preview as in the mockup
- [x] Layout restored on the next launch
- [x] Keyboard access to every pane
- [x] Registered as `extra.dock_layout` with a page in the Pushrod Showcase (1.2)

## Depends on

Extra widgets: 5.4 ([#281](https://github.com/KenSuenobu/rust-pushrod/issues/281)); Pushrod: Pushrod 3.9 [#47](https://github.com/KenSuenobu/rust-pushrod/issues/47) Split view (panes with draggable dividers), Pushrod 9.8 [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) Drag and drop within the application, Pushrod 1.16 [#82](https://github.com/KenSuenobu/rust-pushrod/issues/82) Multiple windows: separate OS windows, each with its own engine

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/dock_layout.rs (new)`, `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.

