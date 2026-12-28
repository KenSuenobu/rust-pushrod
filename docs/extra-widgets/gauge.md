# Gauge: widget roadmap

> **Issue:** [#787](https://github.com/KenSuenobu/rust-pushrod/issues/787) (extra-widgets 7.13) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** S
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/gauge.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

A read-only style of the [dial](dial.md): an analog readout with a scale, colored ranges, and a needle.

Dashboards and instrument panels show measurements on analog gauges; the dial is an input.

*Ideas from:* the analog meters of car and aircraft instrument panels, National Instruments LabVIEW's Meter and Gauge indicators, Grafana's gauge panel, and the Windows Forms AGauge control. Names, look, and behavior are Pushrod's own.

## What it does

`Gauge { min, max, value, warning, danger, ticks, label, unit, smoothing }`: a round face with a scale three quarters of a circle long, labelled ticks, and a needle. The value is also written as text with its unit. A warning and a danger value, both upper thresholds, band the scale. It takes no input or focus. With smoothing, the needle glides to a new value on animation ticks, which the application requests; with reduced motion it jumps.

It is a type of its own rather than a flag on `Dial`, so the knob does not carry ranges, units and smoothing, and the gauge does not carry steps, wrapping and input.

## How it looks

![7.13: Gauge](../mockups/xw-7.13-1.png)

Drawn flat: a white face with a one-pixel rim, the ranges as a band inside it (normal thin and green, warning thicker and amber, danger thickest and red, so they read without color), one-pixel ticks, a three-pixel needle on a round hub, and the label and value below the hub. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

It emits no events. A screen reader hears a read-only value and range, named by the label, with "warning" or "danger" when the value is past a threshold. A new value is announced without the focus moving.

## Acceptance criteria

- [x] The gauge shows values and ranges correctly
- [x] It is read-only and announces its value to screen readers
- [x] Registered as `extra.gauge` with a page in the Pushrod Showcase

## Depends on

Extra widgets: 2.4 ([#127](https://github.com/KenSuenobu/rust-pushrod/issues/127)), the dial.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/dial/gauge.rs (new)`, `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
