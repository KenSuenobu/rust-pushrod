//! The Dice example, driven through `Engine::dispatch` on the headless backend: the slider shows
//! and hides dice, **Roll** picks faces and updates the icons and the total, and the project is
//! sound as Chassis sees it (`chassis check`).

use chassis_dice::app::{self, AppState};
use chassis_dice::generated::ids::icons;
use chassis_dice::{Dice, MAX_DICE, WINDOW_H, WINDOW_W};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;

/// The seed every scripted test uses, so the rolls are the same on every run.
const SEED: u64 = 7;

/// Builds the window without a display and lays it out.
fn start() -> (Engine<AppState>, AppState) {
    let (mut engine, mut state) = app::build(SEED).expect("the form loads");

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

/// Moves the slider to a value with the keyboard: it takes focus, then Home and Right steps.
fn set_dice(engine: &mut Engine<AppState>, state: &mut AppState, count: usize) {
    let slider = state.slider;

    engine.widgets().set_focus(slider);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Home,
            modifiers: Default::default(),
            repeat: false,
        },
        state,
    );
    for _ in 1..count {
        engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Right,
                modifiers: Default::default(),
                repeat: false,
            },
            state,
        );
    }
    settle(engine);
}

/// Returns the text of a label.
fn text(engine: &mut Engine<AppState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// Returns how many die faces are visible.
fn visible(engine: &mut Engine<AppState>, state: &AppState) -> usize {
    state
        .faces
        .iter()
        .filter(|id| !engine.widgets().get(**id).unwrap().is_hidden())
        .count()
}

/// Returns the picture each visible face shows, as the face number `1` to `6`: the icon whose
/// image has the bytes the widget draws.
fn shown(engine: &mut Engine<AppState>, state: &AppState) -> Vec<u8> {
    let pictures: Vec<_> = [
        icons::DIE_1,
        icons::DIE_2,
        icons::DIE_3,
        icons::DIE_4,
        icons::DIE_5,
        icons::DIE_6,
    ]
    .iter()
    .map(|icon| engine.resources().icon(*icon).unwrap().image)
    .collect();

    state
        .faces
        .iter()
        .take(state.dice.count())
        .map(|id| {
            let path = engine
                .widgets()
                .get_as::<IconWidget>(*id)
                .unwrap()
                .path()
                .to_string();
            let data = pushrod::image_data::get(&path).expect("the face has a picture");

            pictures
                .iter()
                .position(|picture| picture.data() == &*data)
                .expect("a face is an icon") as u8
                + 1
        })
        .collect()
}

#[test]
fn it_starts_with_three_unrolled_dice() {
    let (mut engine, state) = start();

    assert_eq!(text(&mut engine, state.dice_label), "Dice: 3");
    assert_eq!(text(&mut engine, state.total_label), "Total: 0");
    assert_eq!(visible(&mut engine, &state), 3);
    assert_eq!(shown(&mut engine, &state), [1, 1, 1]);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Slider>(state.slider)
            .unwrap()
            .get_value(),
        3.0
    );
}

#[test]
fn roll_picks_faces_and_updates_the_icons_and_the_total() {
    let (mut engine, mut state) = start();
    let roll = state.roll;
    let mut expected = Dice::new(SEED);

    expected.roll();
    click(&mut engine, &mut state, roll);

    let faces = shown(&mut engine, &state);

    assert_eq!(state.dice, expected);
    assert_eq!(faces, (0..3).map(|d| expected.face(d)).collect::<Vec<_>>());
    assert!(faces.iter().all(|f| (1..=6).contains(f)));
    assert_eq!(
        text(&mut engine, state.total_label),
        format!(
            "Total: {}",
            faces.iter().map(|&f| u32::from(f)).sum::<u32>()
        )
    );
}

#[test]
fn the_slider_shows_and_hides_dice() {
    let (mut engine, mut state) = start();

    set_dice(&mut engine, &mut state, 1);
    assert_eq!(text(&mut engine, state.dice_label), "Dice: 1");
    assert_eq!(visible(&mut engine, &state), 1);

    set_dice(&mut engine, &mut state, MAX_DICE);
    assert_eq!(text(&mut engine, state.dice_label), "Dice: 4");
    assert_eq!(visible(&mut engine, &state), 4);
}

#[test]
fn the_row_places_only_the_visible_dice() {
    let (mut engine, mut state) = start();

    set_dice(&mut engine, &mut state, 2);

    let first = engine.widgets().get(state.faces[0]).unwrap().get_origin();
    let second = engine.widgets().get(state.faces[1]).unwrap().get_origin();

    assert!(second.x > first.x);
    assert_eq!(first.y, second.y);
}

#[test]
fn a_roll_counts_only_the_dice_in_play() {
    let (mut engine, mut state) = start();
    let roll = state.roll;

    set_dice(&mut engine, &mut state, 1);
    click(&mut engine, &mut state, roll);

    let total = text(&mut engine, state.total_label);

    assert_eq!(total, format!("Total: {}", state.dice.face(0)));
    assert_eq!(state.dice.face(1), 0);
}

#[test]
fn the_dice_are_deterministic_and_in_range() {
    let mut a = Dice::new(42);
    let mut b = Dice::new(42);

    for _ in 0..200 {
        a.set_count(MAX_DICE);
        b.set_count(MAX_DICE);
        a.roll();
        b.roll();
        assert_eq!(a, b);
        assert!((4..=24).contains(&a.total()));
    }
}

#[test]
fn the_count_is_kept_in_range() {
    let mut dice = Dice::new(0);

    dice.set_count(0);
    assert_eq!(dice.count(), 1);
    dice.set_count(99);
    assert_eq!(dice.count(), MAX_DICE);
    assert_eq!(dice.face(99), 0);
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
