//! The Image viewer example, driven through `Engine::dispatch` on the headless backend: the
//! first picture is shown, **Previous** and **Next** (and the **P** and **N** keys) step through
//! `ids::images` in order and update the caption from the string resources, and the project is
//! sound as Chassis sees it (`chassis check`).

use chassis_image_viewer::app::{self, AppState, PICTURES};
use chassis_image_viewer::generated::ids::{images, strings};
use chassis_image_viewer::{WINDOW_H, WINDOW_W, caption_text, step};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::container::Container;
use pushrod_widgets::image_widget::ImageWidget;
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

/// Presses and releases a key with no modifiers.
fn press(engine: &mut Engine<AppState>, state: &mut AppState, key: Key) {
    for event in [
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        InputEvent::KeyUp {
            key,
            modifiers: Modifiers::empty(),
        },
    ] {
        engine.dispatch(event, state);
    }
    settle(engine);
}

/// Returns the text of the caption label.
fn caption(engine: &mut Engine<AppState>, state: &AppState) -> String {
    engine
        .widgets()
        .get_as::<Text>(state.caption)
        .unwrap()
        .get_text()
}

/// Returns the path of the picture the image widget shows.
fn shown(engine: &mut Engine<AppState>, state: &AppState) -> String {
    engine
        .widgets()
        .get_as::<ImageWidget>(state.image)
        .unwrap()
        .path()
        .to_string()
}

/// Returns the key of the picture at an index, as looked up by ID.
fn key_of(engine: &Engine<AppState>, index: usize) -> String {
    engine
        .resources()
        .image(PICTURES[index].0)
        .unwrap()
        .key()
        .to_string()
}

#[test]
fn the_first_picture_is_shown_with_its_caption() {
    let (mut engine, state) = start();

    assert_eq!(caption(&mut engine, &state), "Hills at sunrise  (1 of 3)");
    assert_eq!(shown(&mut engine, &state), key_of(&engine, 0));
}

#[test]
fn next_steps_through_the_pictures_in_order_and_goes_round() {
    let (mut engine, mut state) = start();
    let next = state.next;

    click(&mut engine, &mut state, next);
    assert_eq!(state.current, 1);
    assert_eq!(caption(&mut engine, &state), "Street at dusk  (2 of 3)");
    assert_eq!(shown(&mut engine, &state), key_of(&engine, 1));

    click(&mut engine, &mut state, next);
    assert_eq!(caption(&mut engine, &state), "Harbor at noon  (3 of 3)");
    assert_eq!(shown(&mut engine, &state), key_of(&engine, 2));

    click(&mut engine, &mut state, next);
    assert_eq!(state.current, 0);
    assert_eq!(caption(&mut engine, &state), "Hills at sunrise  (1 of 3)");
}

#[test]
fn previous_goes_back_and_round_from_the_first() {
    let (mut engine, mut state) = start();
    let previous = state.previous;

    click(&mut engine, &mut state, previous);
    assert_eq!(state.current, 2);
    assert_eq!(caption(&mut engine, &state), "Harbor at noon  (3 of 3)");

    click(&mut engine, &mut state, previous);
    assert_eq!(caption(&mut engine, &state), "Street at dusk  (2 of 3)");
    assert_eq!(shown(&mut engine, &state), key_of(&engine, 1));
}

#[test]
fn the_n_and_p_keys_do_what_the_buttons_do() {
    let (mut engine, mut state) = start();

    press(&mut engine, &mut state, Key::Char('n'));
    assert_eq!(state.current, 1);
    assert_eq!(caption(&mut engine, &state), "Street at dusk  (2 of 3)");

    press(&mut engine, &mut state, Key::Char('p'));
    press(&mut engine, &mut state, Key::Char('p'));
    assert_eq!(state.current, 2);
    assert_eq!(caption(&mut engine, &state), "Harbor at noon  (3 of 3)");
}

#[test]
fn each_picture_is_larger_than_the_viewport_and_the_container_scrolls_back_to_the_top() {
    let (mut engine, mut state) = start();
    let container = state.container;

    for index in 0..3 {
        let picture = state.pictures[index].clone();
        let content = engine
            .widgets()
            .get_as::<Container>(container)
            .unwrap()
            .content_size();

        assert_eq!(content, picture.size);
        assert!(content.w > app::VIEWPORT_W || content.h > app::VIEWPORT_H);

        engine
            .widgets()
            .get_as_mut::<Container>(container)
            .unwrap()
            .scroll_by(0, 120);
        assert_ne!(
            engine
                .widgets()
                .get_as::<Container>(container)
                .unwrap()
                .scroll_offset(),
            point(0, 0)
        );

        let next = state.next;

        click(&mut engine, &mut state, next);
        assert_eq!(
            engine
                .widgets()
                .get_as::<Container>(container)
                .unwrap()
                .scroll_offset(),
            point(0, 0)
        );
    }
}

#[test]
fn the_pictures_and_captions_are_resources_by_id() {
    let (engine, state) = start();
    let resources = engine.resources();

    assert_eq!(PICTURES[0], (images::HILLS, strings::CAPTION_HILLS));
    assert_eq!(state.pictures.len(), PICTURES.len());

    for (picture, (image, caption)) in state.pictures.iter().zip(PICTURES) {
        assert_eq!(picture.key, resources.image(image).unwrap().key());
        assert_eq!(picture.caption, resources.string(caption).unwrap());
    }

    assert_eq!(state.pictures[0].size, size(600, 520));
    assert_eq!(state.pictures[1].size, size(600, 640));
    assert_eq!(state.pictures[2].size, size(640, 480));
}

#[test]
fn stepping_goes_round_and_copes_with_no_pictures() {
    assert_eq!(step(0, 3, true), 1);
    assert_eq!(step(2, 3, true), 0);
    assert_eq!(step(0, 3, false), 2);
    assert_eq!(step(1, 3, false), 0);
    assert_eq!(step(0, 0, true), 0);
    assert_eq!(step(0, 0, false), 0);
    assert_eq!(step(0, 1, true), 0);
}

#[test]
fn the_caption_names_the_place_in_the_set() {
    assert_eq!(caption_text("Hills", 0, 3), "Hills  (1 of 3)");
    assert_eq!(caption_text("Harbor", 2, 3), "Harbor  (3 of 3)");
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
