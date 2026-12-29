// Spinner tests: painting goes to a RecordingPainter and time is driven by hand through
// `Engine::advance`, so no window is opened and nothing waits.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::event::{Event, EventMask};
use pushrod::geometry::size;
use pushrod::registry::PropertyValue;
use pushrod::widget::Widget;
use pushrod_widgets::prelude::Spinner as PreludeSpinner;
use pushrod_widgets::spinner::{REVOLUTION, Spinner};
use std::time::{Duration, Instant};

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

/// The colors of the ring's lines, two per segment, in segment order.
fn ring_colors(widget: &dyn Widget) -> Vec<Color> {
    painted(widget)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Line(_, _, c) => Some(c),
            _ => None,
        })
        .collect()
}

/// The index of the segment drawn black.
fn head_of(widget: &dyn Widget) -> usize {
    let colors = ring_colors(widget);

    colors.iter().position(|c| *c == Color::BLACK).unwrap() / 2
}

fn engine_with(spinner: Spinner) -> (Engine<()>, u32) {
    let mut engine: Engine<()> = Engine::new(size(300, 100), 60);
    let id = engine.add_widget(spinner);

    (engine, id)
}

fn get(engine: &mut Engine<()>, id: u32) -> &Spinner {
    engine.widgets().get_as::<Spinner>(id).unwrap()
}

#[test]
fn defaults() {
    let spinner = Spinner::new();

    assert!(!spinner.is_running());
    assert!(!spinner.hides_when_stopped());
    assert!(!spinner.is_outline_mode());
    assert!(!spinner.is_animating());
    assert_eq!(spinner.get_size(), size(16, 16));
    assert_eq!(spinner.event_mask(), EventMask::TIMER | EventMask::ENGINE);
    let _: Option<PreludeSpinner> = None;
    let _ = Spinner::default();
}

#[test]
fn the_size_is_a_square() {
    assert_eq!(Spinner::new().size(24).get_size(), size(24, 24));
}

#[test]
fn start_and_stop_change_the_state_and_invalidate() {
    let mut spinner = Spinner::new();

    spinner.set_invalidated(false);
    spinner.start();
    assert!(spinner.is_running());
    assert!(spinner.is_invalidated());

    spinner.set_invalidated(false);
    spinner.start();
    assert!(!spinner.is_invalidated());

    spinner.stop();
    assert!(!spinner.is_running());
    assert!(spinner.is_invalidated());
}

#[test]
fn a_running_ring_has_twelve_segments_with_a_trail() {
    let spinner = Spinner::new().running(true);
    let colors = ring_colors(&spinner);

    assert_eq!(colors.len(), 24);
    assert_eq!(head_of(&spinner), 0);
    // Segments 0, 11, 10, 9 are the head and its trail; the rest are faint.
    assert_eq!(colors[0], Color::BLACK);
    assert_ne!(colors[22], colors[16]);
    assert_eq!(colors[2 * 5], colors[2 * 6]);
}

#[test]
fn a_stopped_ring_is_still_and_faint() {
    let spinner = Spinner::new();
    let colors = ring_colors(&spinner);

    assert_eq!(colors.len(), 24);
    assert!(colors.iter().all(|c| *c == colors[0]));
    assert_ne!(colors[0], Color::BLACK);
}

#[test]
fn hide_when_stopped_draws_only_the_background() {
    let mut spinner = Spinner::new().hide_when_stopped(true);

    assert_eq!(painted(&spinner).len(), 1);
    assert!(ring_colors(&spinner).is_empty());

    spinner.start();
    assert_eq!(ring_colors(&spinner).len(), 24);

    spinner.stop();
    spinner.set_hide_when_stopped(false);
    assert_eq!(ring_colors(&spinner).len(), 24);
}

#[test]
fn ticks_turn_the_ring_and_keep_animating() {
    let (mut engine, id) = engine_with(Spinner::new().running(true));
    let start = Instant::now();

    engine.widgets().request_animation(id);
    engine.advance(start, &mut ());
    engine.widgets().get_mut(id).unwrap().set_invalidated(false);

    // A quarter turn: segment 3.
    engine.advance(start + REVOLUTION / 4, &mut ());
    assert_eq!(head_of(get(&mut engine, id)), 3);
    assert!(get(&mut engine, id).is_invalidated());
    assert!(engine.widgets().animation_requested());

    // A full turn wraps to the start; a very long gap wraps too.
    engine.advance(start + REVOLUTION, &mut ());
    assert_eq!(head_of(get(&mut engine, id)), 0);
    engine.advance(start + REVOLUTION * 20 + REVOLUTION / 2, &mut ());
    assert_eq!(head_of(get(&mut engine, id)), 6);
}

#[test]
fn a_stopped_spinner_asks_for_no_ticks() {
    let (mut engine, id) = engine_with(Spinner::new());
    let start = Instant::now();

    engine.widgets().request_animation(id);
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_millis(50), &mut ());
    assert!(!engine.widgets().animation_requested());
    assert!(
        ring_colors(get(&mut engine, id))
            .iter()
            .all(|c| *c != Color::BLACK)
    );
}

#[test]
fn stopping_a_running_spinner_ends_the_animation() {
    let (mut engine, id) = engine_with(Spinner::new().running(true));
    let start = Instant::now();

    engine.widgets().request_animation(id);
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_millis(100), &mut ());
    assert!(engine.widgets().animation_requested());

    engine.widgets().get_as_mut::<Spinner>(id).unwrap().stop();
    engine.advance(start + Duration::from_millis(200), &mut ());
    engine.advance(start + Duration::from_millis(300), &mut ());
    assert!(!engine.widgets().animation_requested());
}

#[test]
fn a_hidden_spinner_asks_for_no_ticks() {
    let (mut engine, id) = engine_with(Spinner::new().running(true));
    let start = Instant::now();

    engine.widgets().get_mut(id).unwrap().set_hidden(true);
    assert!(!get(&mut engine, id).is_animating());

    engine.widgets().request_animation(id);
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_millis(100), &mut ());
    assert!(!engine.widgets().animation_requested());

    engine.widgets().get_mut(id).unwrap().set_hidden(false);
    assert!(get(&mut engine, id).is_animating());
}

#[test]
fn outline_mode_is_a_static_hourglass_and_requests_no_ticks() {
    let (mut engine, id) = engine_with(Spinner::new().size(16).running(true));
    let start = Instant::now();

    engine
        .widgets()
        .get_as_mut::<Spinner>(id)
        .unwrap()
        .set_outline_mode(true);
    assert!(get(&mut engine, id).is_outline_mode());
    assert!(!get(&mut engine, id).is_animating());

    let before = painted(get(&mut engine, id));

    assert!(ring_colors(get(&mut engine, id)).is_empty());
    assert!(
        before
            .iter()
            .any(|c| matches!(c, PaintCall::FillRect(_, Color::BLACK)))
    );

    engine.widgets().request_animation(id);
    engine.advance(start, &mut ());
    engine.advance(start + REVOLUTION / 2, &mut ());
    assert!(!engine.widgets().animation_requested());
    assert_eq!(painted(get(&mut engine, id)), before);

    // Back to live drawing: it animates again once a tick is requested.
    engine
        .widgets()
        .get_as_mut::<Spinner>(id)
        .unwrap()
        .set_outline_mode(false);
    assert!(get(&mut engine, id).is_animating());
    assert!(!ring_colors(get(&mut engine, id)).is_empty());
}

#[test]
fn the_engines_outline_mode_applies_and_lifting_it_resumes() {
    let (mut engine, id) = engine_with(Spinner::new().running(true));
    let start = Instant::now();

    engine.set_drawing_mode(DrawingMode::Outline);
    engine.advance(start, &mut ());
    assert!(!get(&mut engine, id).is_animating());
    assert!(ring_colors(get(&mut engine, id)).is_empty());

    engine.set_drawing_mode(DrawingMode::Live);
    engine.advance(start + Duration::from_millis(10), &mut ());
    assert!(get(&mut engine, id).is_animating());
    assert!(engine.widgets().animation_requested());
}

#[test]
fn a_tiny_spinner_does_not_panic() {
    for side in [0, 1, 2, 3, 4, 5, 8] {
        for outline in [false, true] {
            let mut spinner = Spinner::new().size(side).running(true);

            spinner.set_outline_mode(outline);
            painted(&spinner);
        }
    }
}

#[test]
fn it_emits_no_events_of_its_own() {
    let (mut engine, id) = engine_with(Spinner::new().running(true));
    let start = Instant::now();

    engine.widgets().request_animation(id);

    for step in 0..10 {
        engine.advance(start + Duration::from_millis(100 * step), &mut ());
    }

    assert!(
        engine
            .widgets()
            .take_pending_events()
            .iter()
            .all(|e| matches!(e, Event::Engine(_)))
    );
}

#[test]
fn properties_read_and_write() {
    let mut spinner = Spinner::new();

    assert!(
        spinner
            .set_property("running", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        spinner
            .set_property("hide_when_stopped", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        spinner
            .set_property("outline", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(spinner.is_running());
    assert!(spinner.hides_when_stopped());
    assert!(spinner.is_outline_mode());
    assert!(
        !spinner
            .set_property("running", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        spinner
            .set_property("running", &PropertyValue::Text("x".into()))
            .is_err()
    );
    assert!(
        spinner
            .set_property("nope", &PropertyValue::Bool(true))
            .is_err()
    );

    let names: Vec<_> = spinner.properties().into_iter().map(|p| p.name).collect();

    assert!(names.iter().any(|n| n == "running"));
    assert!(names.iter().any(|n| n == "hide_when_stopped"));
    assert!(names.iter().any(|n| n == "outline"));
}

#[test]
fn style_colors_override_the_background_and_head() {
    use pushrod::appearance::StateStyle;
    use pushrod::widget::VisualState;

    let mut spinner = Spinner::new().running(true);
    let style = StateStyle::default()
        .with_background(Color::RGBA(1, 2, 3, 255))
        .with_foreground(Color::RGBA(9, 8, 7, 255));

    spinner.set_style(VisualState::empty(), style);

    let calls = painted(&spinner);

    assert_eq!(calls[0], PaintCall::Fill(Color::RGBA(1, 2, 3, 255)));
    assert_eq!(ring_colors(&spinner)[0], Color::RGBA(9, 8, 7, 255));
}
