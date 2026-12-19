//! The Tip calculator, driven through `Engine::dispatch` on the headless backend: the results
//! start at the values in the mockup, each radio button, slider and edit of the bill changes
//! them, and the project is sound as Chassis sees it (`chassis check`).

use chassis_tip_calculator::app::{self, AppState};
use chassis_tip_calculator::generated::ids::{forms, strings};
use chassis_tip_calculator::{
    WINDOW_H, WINDOW_W, calculate, format_amount, format_count, parse_bill,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::slider::Slider;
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

/// Clicks a window position with the left mouse button.
fn click_at(engine: &mut Engine<AppState>, state: &mut AppState, position: Point) {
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

/// Clicks the center of a widget.
fn click(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId) {
    let position = center(engine, id);

    click_at(engine, state, position);
}

/// Returns the text of a label.
fn text(engine: &mut Engine<AppState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// Returns the tip, the total, and each person's share, as shown.
fn results(engine: &mut Engine<AppState>, state: &AppState) -> (String, String, String) {
    (
        text(engine, state.tip_value),
        text(engine, state.total_value),
        text(engine, state.each_value),
    )
}

/// Returns the radio button at a place in the Tip group, 0 for 10% to 3 for Custom.
fn radio(engine: &mut Engine<AppState>, which: usize) -> WidgetId {
    let radios: Vec<WidgetId> = (0..200)
        .filter(|id| engine.widgets().get_as::<RadioButton>(*id).is_some())
        .collect();

    assert_eq!(radios.len(), 4);
    radios[which]
}

/// Sends a key press.
fn press(engine: &mut Engine<AppState>, state: &mut AppState, key: Key) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        state,
    );
}

/// Types text into the bill field, replacing what is there.
fn type_bill(engine: &mut Engine<AppState>, state: &mut AppState, value: &str) {
    let field = state.bill_field;

    click(engine, state, field);
    press(engine, state, Key::End);
    for _ in 0..12 {
        press(engine, state, Key::Backspace);
    }
    if !value.is_empty() {
        engine.dispatch(InputEvent::Text(value.to_string()), state);
    }
    settle(engine);
}

/// Clicks a slider where the knob sits for a value.
fn slide_to(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId, value: f64) {
    let origin = engine.widgets().absolute_origin(id);
    let along = engine
        .widgets()
        .get_as::<Slider>(id)
        .unwrap()
        .position_of(value);
    let height = engine.widgets().get(id).unwrap().get_size().h as i32;

    click_at(
        engine,
        state,
        point(origin.x + along, origin.y + height / 2),
    );
}

#[test]
fn it_starts_at_the_values_of_the_mockup() {
    let (mut engine, state) = start();

    assert_eq!(
        results(&mut engine, &state),
        ("9.72".into(), "58.32".into(), "19.44".into())
    );
    assert_eq!(text(&mut engine, state.people_label), "People: 3");
    assert_eq!(state.percent(), 20.0);
}

#[test]
fn the_custom_slider_is_hidden_until_custom_is_checked() {
    let (mut engine, mut state) = start();

    assert!(
        engine
            .widgets()
            .get(state.custom_slider)
            .unwrap()
            .is_hidden()
    );
    assert!(
        engine
            .widgets()
            .get(state.custom_label)
            .unwrap()
            .is_hidden()
    );

    let custom = radio(&mut engine, 3);

    click(&mut engine, &mut state, custom);
    assert!(
        !engine
            .widgets()
            .get(state.custom_slider)
            .unwrap()
            .is_hidden()
    );
    assert!(
        engine
            .widgets()
            .get_as::<RadioButton>(custom)
            .unwrap()
            .is_checked()
    );

    let ten = radio(&mut engine, 0);

    click(&mut engine, &mut state, ten);
    assert!(
        engine
            .widgets()
            .get(state.custom_slider)
            .unwrap()
            .is_hidden()
    );
}

#[test]
fn each_percentage_changes_the_results() {
    let (mut engine, mut state) = start();
    let ten = radio(&mut engine, 0);
    let fifteen = radio(&mut engine, 1);

    click(&mut engine, &mut state, ten);
    assert_eq!(
        results(&mut engine, &state),
        ("4.86".into(), "53.46".into(), "17.82".into())
    );

    click(&mut engine, &mut state, fifteen);
    assert_eq!(
        results(&mut engine, &state),
        ("7.29".into(), "55.89".into(), "18.63".into())
    );
}

#[test]
fn the_custom_slider_sets_the_tip() {
    let (mut engine, mut state) = start();
    let custom = radio(&mut engine, 3);
    let slider = state.custom_slider;

    click(&mut engine, &mut state, custom);
    // The slider starts at 25%.
    assert_eq!(text(&mut engine, state.custom_label), "Custom: 25%");
    assert_eq!(results(&mut engine, &state).0, "12.15");

    slide_to(&mut engine, &mut state, slider, 0.0);
    assert_eq!(state.custom_percent, 0);
    assert_eq!(
        results(&mut engine, &state),
        ("0.00".into(), "48.60".into(), "16.20".into())
    );
}

#[test]
fn the_people_slider_splits_the_total() {
    let (mut engine, mut state) = start();
    let slider = state.people_slider;

    slide_to(&mut engine, &mut state, slider, 1.0);
    assert_eq!(state.people, 1);
    assert_eq!(text(&mut engine, state.people_label), "People: 1");
    assert_eq!(results(&mut engine, &state).2, "58.32");

    slide_to(&mut engine, &mut state, slider, 6.0);
    assert_eq!(state.people, 6);
    assert_eq!(results(&mut engine, &state).2, "9.72");
}

#[test]
fn editing_the_bill_recalculates() {
    let (mut engine, mut state) = start();

    type_bill(&mut engine, &mut state, "100");
    assert_eq!(
        results(&mut engine, &state),
        ("20.00".into(), "120.00".into(), "40.00".into())
    );

    type_bill(&mut engine, &mut state, "abc");
    assert_eq!(results(&mut engine, &state).0, "--");

    type_bill(&mut engine, &mut state, "");
    assert_eq!(state.bill, None);
    assert_eq!(results(&mut engine, &state).2, "--");
}

#[test]
fn the_strings_come_from_the_resource_file() {
    let file = pushrod::form::FormFile::from_bytes(app::RESOURCES).unwrap();
    let value =
        |id: pushrod::resource::StringId| file.resources.strings.get(id.0).unwrap().value.clone();

    assert_eq!(forms::MAIN.0, 1);
    assert_eq!(value(strings::BILL_LABEL), "Bill:");
    assert_eq!(value(strings::CURRENCY_FORMAT), "{}");
    assert_eq!(value(strings::TIP_NAME), "Tip:");
    assert_eq!(value(strings::EACH_NAME), "Each:");
}

#[test]
fn the_bill_must_be_a_plain_amount() {
    assert_eq!(parse_bill("48.60"), Some(48.6));
    assert_eq!(parse_bill(" 12 "), Some(12.0));
    assert_eq!(parse_bill(".5"), Some(0.5));
    assert_eq!(parse_bill(""), None);
    assert_eq!(parse_bill("."), None);
    assert_eq!(parse_bill("1.2.3"), None);
    assert_eq!(parse_bill("-5"), None);
    assert_eq!(parse_bill("1e3"), None);
    assert_eq!(parse_bill("99999999999"), None);
}

#[test]
fn the_arithmetic_rounds_to_cents() {
    let amounts = calculate(48.60, 20.0, 3);

    assert_eq!(
        (amounts.tip, amounts.total, amounts.each),
        (9.72, 58.32, 19.44)
    );
    // Fewer than one person counts as one.
    assert_eq!(calculate(10.0, 10.0, 0).each, 11.0);
    assert_eq!(format_amount("{}", 9.7), "9.70");
    assert_eq!(format_amount("${}", 2.5), "$2.50");
    assert_eq!(format_count("People: {}", 3), "People: 3");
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

#[test]
fn the_layout_puts_the_bill_above_the_groups_above_the_results() {
    let (mut engine, state) = start();
    let bill = engine.widgets().absolute_origin(state.bill_field);
    let first = radio(&mut engine, 0);
    let radios = engine.widgets().absolute_origin(first);
    let people = engine.widgets().absolute_origin(state.people_slider);
    let tip = engine.widgets().absolute_origin(state.tip_value);
    let each = engine.widgets().absolute_origin(state.each_value);

    assert!(bill.y < radios.y && radios.y < tip.y);
    // The Tip group is at the left, the Split group at the right, and the results run across.
    assert!(radios.x < people.x);
    assert!(tip.x < each.x);
    assert!(each.x < WINDOW_W as i32 && tip.y < WINDOW_H as i32);
}
