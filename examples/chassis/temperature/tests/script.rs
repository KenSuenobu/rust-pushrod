//! A scripted run through `Engine::dispatch` on the headless backend, the project's checks as
//! Chassis sees it, and the golden screenshot.

use chassis_example_temperature::generated::ids::main as w;
use chassis_example_temperature::screenshot;
use chassis_example_temperature::{AppState, WINDOW_H, WINDOW_W, build, window_size};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use std::path::{Path, PathBuf};

/// The project's folder.
fn project_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Builds the window without a display and lays it out.
fn start() -> (Engine<AppState>, AppState) {
    let mut engine: Engine<AppState> = Engine::new(window_size(), 30);
    let mut state = build(&mut engine).expect("the form loads");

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

/// Returns a widget's rectangle in window coordinates.
fn bounds(engine: &mut Engine<AppState>, id: WidgetId) -> Rect {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    Rect::new(origin.x, origin.y, extent.w, extent.h)
}

/// Clicks the widget's center with the left button.
fn click(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId) {
    let area = bounds(engine, id);
    let position = point(area.x + area.w as i32 / 2, area.y + area.h as i32 / 2);

    engine.dispatch(InputEvent::MouseMove { position }, state);

    for up in [false, true] {
        let (button, clicks) = (MouseButton::Left, 1);

        engine.dispatch(
            if up {
                InputEvent::MouseUp {
                    position,
                    button,
                    clicks,
                }
            } else {
                InputEvent::MouseDown {
                    position,
                    button,
                    clicks,
                }
            },
            state,
        );
    }
}

/// Replaces the text of a field the way a person does: click it, delete what is there, and type.
fn type_into(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId, text: &str) {
    click(engine, state, id);

    let key = |key| InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    };

    engine.dispatch(key(Key::End), state);

    for _ in 0..12 {
        engine.dispatch(key(Key::Backspace), state);
    }

    if !text.is_empty() {
        engine.dispatch(InputEvent::Text(text.into()), state);
    }
}

/// Returns a field's text.
fn field(
    engine: &mut Engine<AppState>,
    state: &AppState,
    index: pushrod::form::FormIndex,
) -> String {
    let id = state.widget(index).expect("the field exists");

    engine.widgets().get_as::<TextField>(id).unwrap().text()
}

/// Returns the slider's value.
fn slider(engine: &mut Engine<AppState>, state: &AppState) -> f64 {
    let id = state.widget(w::SLIDER).expect("the slider exists");

    engine.widgets().get_as::<Slider>(id).unwrap().get_value()
}

/// Returns the note's text.
fn note(engine: &mut Engine<AppState>, state: &AppState) -> String {
    let id = state.widget(w::NOTE).expect("the note exists");

    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

#[test]
fn the_window_opens_at_21_5_degrees() {
    let (mut engine, state) = start();

    assert_eq!(field(&mut engine, &state, w::CELSIUS), "21.5");
    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "70.7");
    assert_eq!(slider(&mut engine, &state), 21.5);
    assert_eq!(note(&mut engine, &state), "");
}

#[test]
fn typing_celsius_updates_fahrenheit_and_the_slider() {
    let (mut engine, mut state) = start();
    let celsius = state.widget(w::CELSIUS).unwrap();

    type_into(&mut engine, &mut state, celsius, "100");

    assert_eq!(field(&mut engine, &state, w::CELSIUS), "100");
    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "212.0");
    assert_eq!(slider(&mut engine, &state), 100.0);
}

#[test]
fn typing_fahrenheit_updates_celsius_and_the_slider() {
    let (mut engine, mut state) = start();
    let fahrenheit = state.widget(w::FAHRENHEIT).unwrap();

    type_into(&mut engine, &mut state, fahrenheit, "-40");

    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "-40");
    assert_eq!(field(&mut engine, &state, w::CELSIUS), "-40.0");
    assert_eq!(slider(&mut engine, &state), -40.0);
}

#[test]
fn dragging_the_slider_updates_both_fields() {
    let (mut engine, mut state) = start();
    let id = state.widget(w::SLIDER).unwrap();
    let area = bounds(&mut engine, id);
    let left = point(area.x + 2, area.y + area.h as i32 / 2);

    engine.dispatch(InputEvent::MouseMove { position: left }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: left,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position: left,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );

    let celsius = slider(&mut engine, &state);

    assert!(celsius < -35.0, "the knob went to the left end: {celsius}");
    assert_eq!(
        field(&mut engine, &state, w::CELSIUS),
        format!("{celsius:.1}")
    );
    assert_eq!(
        field(&mut engine, &state, w::FAHRENHEIT),
        format!("{:.1}", celsius * 9.0 / 5.0 + 32.0)
    );
}

#[test]
fn text_that_is_not_a_number_shows_the_note_and_changes_nothing_else() {
    let (mut engine, mut state) = start();
    let celsius = state.widget(w::CELSIUS).unwrap();

    // Deleting "21.5" one key at a time leaves "2" as the last number, so that is what the
    // other widgets keep showing while "warm" is typed.
    type_into(&mut engine, &mut state, celsius, "warm");

    assert_eq!(note(&mut engine, &state), "Enter a number, like 21.5");
    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "35.6");
    assert_eq!(slider(&mut engine, &state), 2.0);

    // A number again clears the note.
    type_into(&mut engine, &mut state, celsius, "0");

    assert_eq!(note(&mut engine, &state), "");
    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "32.0");
}

#[test]
fn an_empty_field_is_not_an_error() {
    let (mut engine, mut state) = start();
    let celsius = state.widget(w::CELSIUS).unwrap();

    type_into(&mut engine, &mut state, celsius, "");

    // No note, and the other widgets keep the last number they were given ("2").
    assert_eq!(note(&mut engine, &state), "");
    assert_eq!(field(&mut engine, &state, w::CELSIUS), "");
    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "35.6");
}

#[test]
fn a_value_beyond_the_slider_leaves_the_knob_at_its_end() {
    let (mut engine, mut state) = start();
    let celsius = state.widget(w::CELSIUS).unwrap();

    type_into(&mut engine, &mut state, celsius, "250");

    assert_eq!(field(&mut engine, &state, w::FAHRENHEIT), "482.0");
    assert_eq!(slider(&mut engine, &state), 100.0);
}

#[test]
fn chassis_check_finds_nothing() {
    let project = chassis::project::open_project(project_dir()).expect("the project opens");
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let problems: Vec<String> = chassis::cli::check(&project, &registry)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(problems, Vec::<String>::new(), "run: chassis generate");
}

/// Reads a PNG's size and pixels.
fn load(path: &Path) -> (png::OutputInfo, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    ))
    .read_info()
    .expect("the PNG decodes");
    let mut data = vec![0; reader.output_buffer_size().expect("the PNG has a size")];
    let info = reader.next_frame(&mut data).expect("the PNG has a frame");

    data.truncate(info.buffer_size());
    (info, data)
}

#[test]
fn the_window_matches_its_golden_screenshot() {
    if std::env::var_os("PUSHROD_GOLDEN").is_none() {
        eprintln!("skipped: set PUSHROD_GOLDEN=1 to render the window and compare it");

        return;
    }

    screenshot::prepare_sdl();

    let golden = project_dir().join("golden/temperature.png");
    let actual = std::env::temp_dir().join(format!("temperature-{}.png", std::process::id()));

    screenshot::render(&actual).expect("the window renders");

    let (actual_info, actual_data) = load(&actual);
    let (golden_info, golden_data) = load(&golden);

    let _ = std::fs::remove_file(&actual);

    assert_eq!(
        (actual_info.width, actual_info.height),
        (golden_info.width, golden_info.height)
    );
    assert!(
        actual_data == golden_data,
        "the window differs from {}",
        golden.display()
    );
}
