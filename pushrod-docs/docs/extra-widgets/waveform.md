---
sidebar_position: 10.8
title: Waveform
description: "Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop and loop controls."
---

# Waveform

Audio editors, sound libraries, and media applications need to see and select audio. `Waveform` (module `pushrod_extra_widgets::waveform`, registered as `extra.waveform`) draws the samples of one or more channels as a waveform, with a time ruler, numbered markers, a playhead, a selection, a scroll bar, and a transport bar with Play and Pause, Stop, Loop, and the time.

![Six frames of the waveform: twenty seconds of a stereo melody with two markers and 6 to 9 seconds selected; a drag across the lanes selecting; playing, with Play showing Pause; looping, with Loop pressed; a third marker added at the playhead; and zoomed in past the samples, joined by lines with a dot on each](/img/screenshots/waveform.png)

```mermaid
flowchart LR
    App["The application"] -->|"set_audio(rate, channels)"| Cache["Peak cache:<br/>smallest and largest sample<br/>of every block"]
    Cache --> Lanes["A lane for each channel,<br/>any zoom"]
    Lanes -->|"drag, click, M, Home, End"| Changed["WaveformChanged<br/>(times in seconds)"]
    Transport["Play, Stop, Loop, Space, L"] --> Clock["The playhead moves<br/>in real time"]
    Transport -->|"Play, Pause, Stop, LoopOn, LoopOff"| Moved["TransportChanged"]
    Clock -->|"the end, without looping"| Moved
    Changed --> App
    Moved -->|"start or stop the sound"| App
```

## The audio

Give the waveform the sample rate and one list of samples for each channel, from -1 to 1: one list for mono, two for stereo, left first. The waveform keeps them, so an application that plays the audio can read them back with `get_channel(index)`.

Giving the audio measures it once, in one pass, into a cache of the smallest and largest sample of every block of 64 frames, of every 128, and so on up to the whole recording. Drawing a column then reads at most 64 samples at each end and two blocks of each size, so an hour of audio draws as quickly as a second, and zooms from the whole hour to its single samples without a pause.

Channels of different lengths are cut to the shortest. A sample that is not a number is taken as silence, and one beyond -1 or 1 is drawn at the edge of its lane.

## Creating one

```rust checked title="src/player.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::waveform::{
    TransportAction, Waveform, WaveformCallbacks, WaveformChange,
};

/// Adds two seconds of a tone; the state keeps the last selection and whether to play.
///
/// # Arguments
///
/// * `engine` - The engine to add the waveform to.
pub fn build(engine: &mut Engine<(Option<(f64, f64)>, bool)>) {
    let rate = 8_000;
    let tone: Vec<f32> = (0..2 * rate)
        .map(|i| (i as f32 * 0.25).sin() * 0.8)
        .collect();
    let waveform = engine.add_widget(
        Waveform::new()
            .audio(rate as u32, vec![tone])
            .looping(true)
            .at(10, 10),
    );

    engine.on_waveform_change(waveform, |state, _ui, _id, change| {
        if let WaveformChange::Selected { start, end } = change {
            state.0 = Some((start, end));
        }
    });
    engine.on_transport(waveform, |state, _ui, _id, action, _at| {
        state.1 = action == TransportAction::Play;
    });
}
```

| Method | What it does |
|---|---|
| `Waveform::new()` | A waveform with no audio, 600 by 240 pixels, not looping. |
| `.audio(rate, channels)`, `set_audio(..)` | The audio. Clears the selection and markers, puts the playhead at the start, stops playing, and shows the whole recording. |
| `get_rate()`, `channel_count()`, `frames()`, `duration()` | The frames a second, the channels, and how long the audio is, in frames and in seconds. |
| `get_channel(index)` | The samples of a channel, or `None`. |
| `get_selection()`, `set_selection(..)` | The selection's start and end, in seconds, or `None`. |
| `selected_frames()` | The selected frames, as a range, to play or copy them. |
| `get_markers()`, `set_markers(..)`, `add_marker(at)` | The markers' times, in seconds, in the order they were added; a marker's place is the number on its flag, less one. |
| `get_playhead()`, `set_playhead(..)` | Where the playhead is, in seconds. |
| `play()`, `pause()`, `stop()`, `is_playing()` | Moves the playhead in real time, stops it, or stops it and takes it back to the selection's start; see [Playing](#playing). |
| `.looping(on)`, `set_looping(..)`, `is_looping()` | Whether playing goes around again at the end. |
| `get_frames_per_pixel()`, `set_frames_per_pixel(..)`, `zoom_to_fit()` | The zoom: the frames each pixel shows, from 1/32 (32 pixels a sample) to the whole recording. |
| `visible_time()`, `scroll_to(at)` | The seconds the lanes show, and scrolling a time to their left edge. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The ruler, the scroll bar, and the transport bar keep their heights; the lanes take the rest. |

Times are seconds from the start of the audio, as `f64`, and are kept to the frame. Changing the waveform from code posts no event.

## What it draws

| Part | How it looks |
|---|---|
| Ruler | The times, a label every 1 millisecond to an hour, at least 80 pixels apart, written `M:SS` (or `H:MM:SS` for an hour or more) with as many decimals as the step needs. |
| Lanes | One for each channel, with a gray line at silence; stereo lanes are named `L` and `R`. |
| Zoomed out | Each column of pixels is a line from the smallest to the largest sample under it. |
| Zoomed in past one sample a pixel | The samples joined by lines, with a dot on each once they are six pixels apart. |
| Selection | Inverted: black behind a white waveform. |
| Markers | A black flag in the ruler with the marker's number, and a dotted line down the lanes. |
| Playhead | A line down the lanes, white in the selection, with a mark at the foot of the ruler. |
| Transport bar | Play (two bars while playing, for Pause), Stop, and Loop, pressed while looping; then the playhead's time and the length, such as `0:07.250 / 0:20.000`, and the selection's times at the right. With no audio, the buttons are dimmed. |

## Playing

The waveform does not play sound: the application plays the audio, and the waveform shows where it is. `play()`, or Play and Space for the user, moves the playhead in real time:

- With a selection, a playhead outside it goes to its start first, and playing stops at its end. Without one, it plays to the end of the audio, starting again from the start if the playhead was at the end.
- When looping, the playhead goes around again, from the selection's end to its start, or from the end of the audio to its start.
- Reaching the end without looping stops the playhead there and posts `TransportChanged` with `TransportAction::Ended`.
- While playing, the lanes scroll a page at a time to keep the playhead in view.

An application that plays the sound starts its audio on `TransportAction::Play`, from `get_playhead()` to the end of `selected_frames()` (or of the audio), and stops it on `Pause`, `Stop`, and `Ended`. It may call `set_playhead` now and then with where its sound really is. The `waveform_player` example does this with an SDL audio queue:

```text
cargo run -p pushrod-extra-showcase --example waveform_player
cargo run -p pushrod-extra-showcase --example waveform_player -- some.wav
```

### In a form file

`extra.waveform` takes the common properties and this one. It starts with no audio; give it its samples with `set_audio`.

| Property | What it holds | Default |
|---|---|---|
| `looping` | Whether playing goes around again at the end (a bool) | `false` |

## Mouse and keyboard

| Input | What it does |
|---|---|
| Drag across the lanes | Selects the time dragged over; the playhead goes to its start. |
| Shift+click in the lanes | Selects from the selection's other end, or from the playhead, to there. |
| Click in the lanes | Moves the playhead there and clears the selection. |
| Click or drag in the ruler | Moves the playhead. |
| Drag a marker's flag | Moves the marker. |
| Click ▶ or ❚❚, Space | Plays from the playhead, or pauses. |
| Click ■ | Stops: the playhead goes back to the selection's start, or the start. |
| Click ⟲, `L` | Turns looping on or off. |
| `M` | Adds a marker at the playhead. |
| Home, End | Moves the playhead to the start or the end. |
| Escape | Clears the selection. |
| Wheel, sideways wheel, the `"time"` scroll bar, Left, Right | Scrolls. |
| Ctrl+wheel, `+`, `-` | Zooms in or out by half again, keeping the time under the pointer, or at the middle of the lanes, in place. |
| `0` | Zooms out to the whole recording. |

Resting the pointer on a transport button shows its name.

## Parts

`Waveform` is a composite. Its part can be retrieved and restyled:

| Part | Widget | What it is |
|---|---|---|
| `"time"` | `ScrollBar` | scrolls the lanes |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `WaveformChanged { id, change }` (a custom event) | The user selected or cleared a time, added or moved a marker, or moved the playhead. `change` is a `WaveformChange`: `Selected { start, end }`, `SelectionCleared`, `MarkerAdded { index, at }`, `MarkerMoved { index, at }`, or `PlayheadMoved { at }`, with the times in seconds | `on_waveform_change(id, \|state, ui, id, change\| ..)`, from `WaveformCallbacks` |
| `TransportChanged { id, action, at }` (a custom event) | The user played, paused, stopped, or turned looping on or off, or playing reached the end. `action` is a `TransportAction`: `Play`, `Pause`, `Stop`, `LoopOn`, `LoopOff`, or `Ended`, and `at` is where the playhead is, in seconds | `on_transport(id, \|state, ui, id, action, at\| ..)`, from `WaveformCallbacks` |

The waveform already holds the change when the event arrives.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Waveform**: see [The Extra Showcase](extra-showcase.md). For sound, run the `waveform_player` example above.

## Design credits

Inspired by: the waveform views of Audacity, Ardour, Adobe Audition, and Apple's Logic Pro and GarageBand, and the transport controls of media players and tape decks. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
