# Charts: line, bar, area, and donut: widget roadmap

> **Issue:** [#474](https://github.com/KenSuenobu/rust-pushrod/issues/474) (extra-widgets 4.16) · **Epic 4:** Data views · **Milestone:** Extra widgets 3: specialized views and assistants · **Size:** L
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/charts.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Line, bar, area, and donut charts with axes, legends, hover values, and monochrome-safe series.

Dashboards, reports, and monitoring tools need charts, and there is nothing in Pushrod to draw one; applications fall back to images made elsewhere.

*Ideas from:* Qt Charts, Swift Charts, Excel's chart types, Edward Tufte's data-ink guidance. Names and behavior are Pushrod's own.

## What it does

`Chart` with `LineSeries`, `BarSeries` (grouped or stacked), `AreaSeries`, and `DonutChart`: axes with readable tick values, labels, light gridlines, and a legend. Each series also gets a marker or fill pattern (solid, hollow, dark, light, dithered), so charts read in monochrome and for color-blind users. Hovering shows the value in a tooltip (Pushrod 2.13); series longer than the plot's width are reduced to one point per pixel column with min and max kept; charts export through Pushrod's render-to-image (Pushrod 1.35, #473); the accessibility description lists series and values, and a data table view can be toggled.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![4.16: Charts: line, bar, area, and donut](../mockups/xw-4.16-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and text; inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PointClicked { id, series, index }` | A point or bar is clicked | `on_point_click(id, ..)` |
| `SliceClicked { id, index }` | A donut slice is clicked | `on_slice_click(id, ..)` |
| `PointHovered { id, series, index }` | Hover over a value | `on_point_hover(id, ..)` |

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

- [ ] Line, bar, area, and donut charts as in the mockup
- [ ] Series distinguishable in pure black and white
- [ ] Hover tooltips and click events
- [ ] 100,000 points draw in under 16 ms
- [ ] Export to PNG
- [ ] Values readable by screen readers
- [ ] Registered as `extra.charts` with a page in the Pushrod Showcase (1.2)

## Depends on

Extra widgets: 1.1 ([#252](https://github.com/KenSuenobu/rust-pushrod/issues/252)); Pushrod: Pushrod 2.10 [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) Custom paint widget (closure-drawn), Pushrod 2.13 [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) Tooltips

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`. Anything missing from the core is added to the core first.
- **Modules:** `pushrod-extra-widgets/src/charts.rs (new)`, `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls; no per-frame CPU pixel work.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.

