//! The Stopwatch example, driven through `Engine::dispatch` and `Engine::advance` on the
//! headless backend: start, lap, stop, and reset, the buttons enabled by state, the timer, and
//! the project as Chassis sees it (`chassis check`).

use chassis_stopwatch::app::{self, AppState};
use chassis_stopwatch::generated::ids::strings;
use chassis_stopwatch::stopwatch::{Stopwatch, format_time, lap_texts};
use chassis_stopwatch::{WINDOW_H, WINDOW_W, refresh};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::text::Text;
use std::time::{Duration, Instant};

/// Builds the window without a display and lays it out.
fn start() -> (Engine<AppState>, AppState) {
    let (mut engine, mut state) = app::build().expect("the form loads");

    engine.run_idle(&mut state);
    settle(&mut engine);
    (engine, state)
}

/// Draws frames until the layout settles, so widgets have their places.
fn settle(engine: &mut Engine<AppState>) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Returns the center of a widget, in window coordinates.
fn center(engine: &mut Engine<AppState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Clicks a widget with the left mouse button.
fn click(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId) {
    let position = center(engine, id);

    engine.dispatch(InputEvent::MouseMove { position }, state);
    for event in [
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }
    settle(engine);
}

/// Returns the text of a label.
fn text(engine: &mut Engine<AppState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// Returns the caption of a button.
fn caption(engine: &mut Engine<AppState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Button>(id).unwrap().get_text()
}

/// Returns whether a widget is enabled.
fn enabled(engine: &mut Engine<AppState>, id: WidgetId) -> bool {
    engine.widgets().get(id).unwrap().is_enabled()
}

/// Gives the clock a time of its own choosing and shows it, as a tick of the timer would.
fn show(engine: &mut Engine<AppState>, state: &mut AppState, now: Instant) {
    state.watch.tick(now);
    refresh(state, engine.widgets());
}

fn secs(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

#[test]
fn it_starts_at_zero_with_only_start_enabled() {
    let (mut engine, state) = start();

    assert_eq!(text(&mut engine, state.time_label), "00:00.00");
    assert_eq!(caption(&mut engine, state.start_stop), "Start");
    assert!(enabled(&mut engine, state.start_stop));
    assert!(!enabled(&mut engine, state.lap));
    assert!(!enabled(&mut engine, state.reset));
}

#[test]
fn start_stop_runs_and_stops_the_clock() {
    let (mut engine, mut state) = start();
    let button = state.start_stop;

    click(&mut engine, &mut state, button);
    assert!(state.watch.is_running());
    assert_eq!(caption(&mut engine, state.start_stop), "Stop");
    assert!(enabled(&mut engine, state.lap));
    assert!(!enabled(&mut engine, state.reset));

    click(&mut engine, &mut state, button);
    assert!(!state.watch.is_running());
    assert_eq!(caption(&mut engine, state.start_stop), "Start");
    assert!(!enabled(&mut engine, state.lap));
}

#[test]
fn the_timer_ticks_through_the_engine() {
    let (mut engine, mut state) = start();

    engine.advance(Instant::now() + Duration::from_secs(1), &mut state);
    assert!(state.ticks > 0, "the timer's tick handler ran");
}

#[test]
fn the_display_follows_the_clock() {
    let (mut engine, mut state) = start();
    let button = state.start_stop;
    let t0 = Instant::now();

    click(&mut engine, &mut state, button);
    state.watch = {
        let mut watch = Stopwatch::new();

        watch.start(t0);
        watch
    };
    show(&mut engine, &mut state, t0 + secs(161.37));

    assert_eq!(text(&mut engine, state.time_label), "02:41.37");

    let bar = engine
        .widgets()
        .get_as::<ProgressBar>(state.progress)
        .unwrap();

    assert_eq!(bar.max(), 60.0);
    assert!((bar.get_value().unwrap() - 41.37).abs() < 0.01);
}

#[test]
fn laps_show_newest_first_and_only_five() {
    let (mut engine, mut state) = start();
    let t0 = Instant::now();

    state.watch.start(t0);

    let mut now = t0;

    for length in [59.39, 49.88, 52.10, 1.0, 2.0, 3.0] {
        now += secs(length);
        state.watch.lap(now);
    }
    show(&mut engine, &mut state, now);

    assert_eq!(text(&mut engine, state.lap_labels[0]), "Lap 6   00:03.00");
    assert_eq!(text(&mut engine, state.lap_labels[4]), "Lap 2   00:49.88");
}

#[test]
fn reset_clears_the_clock_and_the_laps() {
    let (mut engine, mut state) = start();
    let (start_stop, lap, reset) = (state.start_stop, state.lap, state.reset);

    click(&mut engine, &mut state, start_stop);
    click(&mut engine, &mut state, lap);
    assert_eq!(state.watch.laps().len(), 1);
    assert!(!text(&mut engine, state.lap_labels[0]).is_empty());

    click(&mut engine, &mut state, start_stop);
    assert!(enabled(&mut engine, state.reset));

    click(&mut engine, &mut state, reset);
    assert_eq!(text(&mut engine, state.time_label), "00:00.00");
    assert_eq!(text(&mut engine, state.lap_labels[0]), "");
    assert!(!enabled(&mut engine, state.reset));
}

#[test]
fn laps_are_the_time_since_the_last_lap() {
    let t0 = Instant::now();
    let mut watch = Stopwatch::new();

    assert_eq!(watch.lap(t0), None, "a stopped clock has no laps");
    watch.start(t0);
    assert_eq!(watch.lap(t0 + secs(10.0)), Some(secs(10.0)));
    assert_eq!(watch.lap(t0 + secs(25.5)), Some(secs(15.5)));
    watch.stop(t0 + secs(30.0));
    assert_eq!(watch.elapsed(), secs(30.0));
    watch.start(t0 + secs(100.0));
    watch.stop(t0 + secs(101.0));
    assert_eq!(watch.elapsed(), secs(31.0), "time stopped is not counted");
}

#[test]
fn times_and_laps_are_formatted() {
    assert_eq!(format_time(Duration::ZERO), "00:00.00");
    assert_eq!(format_time(secs(161.37)), "02:41.37");
    assert_eq!(format_time(secs(3599.99)), "59:59.99");
    assert_eq!(lap_texts(&[]).len(), 5);
    assert!(lap_texts(&[]).iter().all(String::is_empty));
    assert_eq!(lap_texts(&[secs(1.5)])[0], "Lap 1   00:01.50");
}

#[test]
fn the_progress_bar_wraps_each_minute() {
    let t0 = Instant::now();
    let mut watch = Stopwatch::new();

    watch.start(t0);
    watch.tick(t0 + secs(60.0));
    assert_eq!(watch.seconds_into_minute(), 0.0);
    watch.tick(t0 + secs(75.25));
    assert!((watch.seconds_into_minute() - 15.25).abs() < 0.001);
}

#[test]
fn the_button_captions_come_from_the_strings() {
    let file = pushrod::form::FormFile::from_bytes(app::RESOURCES).unwrap();

    for (id, value) in [
        (strings::START.0, "Start"),
        (strings::STOP.0, "Stop"),
        (strings::LAP.0, "Lap"),
        (strings::RESET.0, "Reset"),
    ] {
        assert_eq!(file.resources.strings.get(id).unwrap().value, value);
    }
}

#[test]
fn chassis_check_finds_nothing() {
    let project = chassis::project::open_project(env!("CARGO_MANIFEST_DIR")).expect("it opens");
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let problems: Vec<String> = chassis::cli::check(&project, &registry)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(problems.is_empty(), "{problems:#?}");
}
