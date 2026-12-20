# Stopwatch

A stopwatch: a large time label (`MM:SS.cc`), a progress bar for the current minute, **Start/Stop**,
**Lap**, and **Reset** buttons, and labels for the last five laps, newest first.

```sh
cargo run -p chassis-stopwatch
```

Or open `examples/chassis/stopwatch/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| Strings | `START`, `STOP`, `LAP`, `RESET` (`generated::ids::strings`), the button captions |
| Handlers | `on_start_stop_clicked`, `on_lap_clicked`, `on_reset_clicked` in `src/forms/main.rs`; the timer's `on_tick` in `src/timer.rs` |

**Lap** is enabled only while the stopwatch runs; **Reset** only while it is stopped and has
counted time or laps. A lap is the time since the previous lap.

## What it exercises

**Chassis**

- Dropping a `Text` label, a `ProgressBar`, three `Button`s, and five more labels on a form
- Widget IDs for each of them (`TIME_LABEL`, `MINUTE_PROGRESS`, `START_STOP`, `LAP`, `RESET`, `LAP_1` to `LAP_5`)
- String resources by ID, used as button captions
- The default handler for each button
- `chassis generate` and `chassis check`; a tick handler that is no widget's event lives outside
  the handler file, in `src/timer.rs`
- Run (F5)

**Pushrod**

- `Engine::on_timer`, a repeating timer that calls `on_tick` every 10 ms
- `ProgressBar` (`set_max`, `set_value`)
- `Widget::set_enabled`, to enable and disable buttons by state
- `Text` and `Button` (`set_text`) updated from state
- `Engine::dispatch` and `Engine::advance` on the headless backend (`tests/stopwatch.rs`)

## Files

- `stopwatch.prsc`: the resource file.
- `src/forms/main.rs`: the button handlers.
- `src/stopwatch.rs`: the clock (start, stop, lap, reset) and the text it shows. It reads no clock
  of its own, so tests give it any times they like.
- `src/timer.rs`: the tick handler.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p chassis -- generate examples/chassis/stopwatch`.
- `examples/make_stopwatch_resources.rs`: made the first version of `stopwatch.prsc`; the project is
  maintained in Chassis since.
- `tests/stopwatch.rs`: clicks the buttons and ticks the timer, and checks the labels, the bar,
  and which buttons are enabled.

The mockup is `docs/mockups/chassis-example-stopwatch-1.png`. All text is fictional.
