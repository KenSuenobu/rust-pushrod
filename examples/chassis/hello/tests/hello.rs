//! The Hello example, driven through `Engine::dispatch` on the headless backend: the label
//! starts at `Clicked 0 times`, each click on **Click Me** updates it, and the project is sound
//! as Chassis sees it (`chassis check`).

use chassis_hello::app::{self, AppState};
use chassis_hello::generated::ids::strings;
use chassis_hello::{WINDOW_H, WINDOW_W, click_message};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;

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

#[test]
fn the_count_label_starts_at_zero() {
    let (mut engine, state) = start();

    assert_eq!(text(&mut engine, state.count_label), "Clicked 0 times");
}

#[test]
fn each_click_updates_the_label() {
    let (mut engine, mut state) = start();
    let button = state.button;

    click(&mut engine, &mut state, button);
    assert_eq!(state.clicks, 1);
    assert_eq!(text(&mut engine, state.count_label), "Clicked 1 time");

    click(&mut engine, &mut state, button);
    click(&mut engine, &mut state, button);
    assert_eq!(state.clicks, 3);
    assert_eq!(text(&mut engine, state.count_label), "Clicked 3 times");
}

#[test]
fn the_greeting_comes_from_the_greeting_string() {
    let file = pushrod::form::FormFile::from_bytes(app::RESOURCES).unwrap();
    let entry = file
        .resources
        .strings
        .get(strings::GREETING.0)
        .expect("the GREETING string exists");

    assert_eq!(entry.value, "Hello from Chassis!");
}

#[test]
fn the_message_is_singular_for_one_click() {
    assert_eq!(click_message(1), "Clicked 1 time");
    assert_eq!(click_message(0), "Clicked 0 times");
    assert_eq!(click_message(3), "Clicked 3 times");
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
