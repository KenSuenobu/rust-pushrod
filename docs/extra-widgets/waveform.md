# Waveform view and transport bar: widget roadmap

> **Issue:** [#785](https://github.com/KenSuenobu/rust-pushrod/issues/785) (extra-widgets 7.11) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/waveform.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop and loop controls.

Audio editing, sound-library and media apps need to see and select audio.

*Ideas from:* the waveform views of Audacity, Ardour, Adobe Audition, and Apple's Logic Pro and GarageBand, and the transport controls of media players and tape decks. Names, look, and behavior are Pushrod's own.

## What it does

`Waveform` holds the samples of one or more channels (mono or stereo) and draws a lane for each, under a time ruler and over a scroll bar and a transport bar.

- **Peak cache**: giving the audio measures it once into the smallest and largest sample of every block of 64 frames, 128, and so on up to the whole recording, so drawing costs the same for an hour as for a second.
- **Zoom and scroll**: from the whole recording to 32 pixels a sample. Zoomed out, a column is a line from its smallest to its largest sample; zoomed in past one sample a pixel, the samples are joined by lines, with a dot on each from six pixels apart. Ctrl+wheel, `+`, and `-` zoom by half again around the pointer; `0` shows it all.
- **Selection**: dragging across the lanes selects, inverted; Shift+click extends it; a click moves the playhead and clears it.
- **Markers**: `M` adds one at the playhead; each has a numbered flag in the ruler that drags it.
- **Playhead**: clicking in the ruler or the lanes moves it; while playing it moves in real time, through the selection or to the end, around again when looping.
- **Transport bar**: Play (Pause while playing), Stop, Loop, the playhead's time and the length, and the selection's times.
- **Playback**: the widget plays no sound; the application plays it on the transport's events. The `waveform_player` example plays the selection through SDL audio.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.11: Waveform view and transport bar](../mockups/xw-7.11-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and lines. The waveform is black on white, the selection inverted, markers are black flags with dotted lines, and the Loop button is inverted while looping. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `WaveformChanged { id, change }` | The user selected or cleared a time, added or moved a marker, or moved the playhead; times in seconds | `on_waveform_change(id, ..)` |
| `TransportChanged { id, action, at }` | The user played, paused, stopped, or turned looping on or off, or playing reached the end | `on_transport(id, ..)` |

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

- [x] A one-hour file zooms from overview to samples smoothly
- [x] Selection and markers report times
- [x] The example plays the selection

## Depends on

Nothing.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/waveform.rs (new)`, with the peak cache in `waveform/peaks.rs`; `pushrod-docs`
- **Example:** `pushrod-extra-showcase/examples/waveform_player.rs`, which plays through SDL audio.
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
