//! The Quiz example, driven through `Engine::dispatch` on the headless backend: the questions are
//! read from the `QUESTIONS` file resource, each click on **Next** scores the chosen answer, the
//! last question shows the score in an alert, and the project is sound as Chassis sees it
//! (`chassis check`).

use chassis_quiz::app::{self, AppState};
use chassis_quiz::generated::ids::{files, strings};
use chassis_quiz::{ANSWERS, WINDOW_H, WINDOW_W, fill_template, parse_questions};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::radio_button::RadioButton;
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

/// Returns the label of the progress bar's position and its value.
fn progress(engine: &mut Engine<AppState>, state: &AppState) -> (String, f64) {
    let value = engine
        .widgets()
        .get_as::<ProgressBar>(state.progress)
        .unwrap()
        .get_value()
        .unwrap();

    (text(engine, state.progress_label), value)
}

/// Clicks one of the answers.
fn choose(engine: &mut Engine<AppState>, state: &mut AppState, index: usize) {
    let id = state.answers[index];

    click(engine, state, id);
}

/// Clicks the answer of the question being asked that is right (or wrong, when `right` is false),
/// then Next.
fn answer(engine: &mut Engine<AppState>, state: &mut AppState, right: bool) {
    let correct = state.questions[state.current].correct;
    let index = if right {
        correct
    } else {
        (correct + 1) % ANSWERS
    };
    let next = state.next;

    choose(engine, state, index);
    click(engine, state, next);
}

#[test]
fn the_questions_are_read_from_the_file_resource() {
    let (_engine, state) = start();

    assert_eq!(state.questions.len(), 10);
    assert_eq!(state.questions[3].text, "Which planet has the most moons?");
    assert_eq!(
        state.questions[3].answers[state.questions[3].correct],
        "Saturn"
    );
}

#[test]
fn the_first_question_is_shown_with_none_chosen() {
    let (mut engine, state) = start();

    assert_eq!(
        text(&mut engine, state.question),
        "Which color is the sky on a clear day?"
    );
    assert_eq!(
        progress(&mut engine, &state),
        ("Question 1 of 10".to_string(), 1.0)
    );
    assert_eq!(chassis_quiz::app::chosen(engine.widgets(), &state), None);
    assert_eq!(
        engine
            .widgets()
            .get_as::<RadioButton>(state.answers[1])
            .unwrap()
            .get_text(),
        "Blue"
    );
}

#[test]
fn next_does_nothing_until_an_answer_is_chosen() {
    let (mut engine, mut state) = start();
    let next = state.next;

    click(&mut engine, &mut state, next);
    assert_eq!(state.current, 0);
    assert_eq!(state.score, 0);
}

#[test]
fn choosing_an_answer_unchecks_the_others() {
    let (mut engine, mut state) = start();

    choose(&mut engine, &mut state, 2);
    choose(&mut engine, &mut state, 1);
    assert_eq!(chassis_quiz::app::chosen(engine.widgets(), &state), Some(1));
}

#[test]
fn next_scores_the_answer_and_shows_the_next_question() {
    let (mut engine, mut state) = start();

    answer(&mut engine, &mut state, true);
    assert_eq!(state.current, 1);
    assert_eq!(state.score, 1);
    assert_eq!(
        text(&mut engine, state.question),
        "How many legs does a spider have?"
    );
    assert_eq!(
        progress(&mut engine, &state),
        ("Question 2 of 10".to_string(), 2.0)
    );
    assert_eq!(chassis_quiz::app::chosen(engine.widgets(), &state), None);

    answer(&mut engine, &mut state, false);
    assert_eq!(state.current, 2);
    assert_eq!(state.score, 1);
}

#[test]
fn the_last_question_shows_the_score_in_an_alert() {
    let (mut engine, mut state) = start();

    for i in 0..10 {
        assert!(engine.widgets().top_modal().is_none());
        if i == 9 {
            let next = state.next;
            assert_eq!(
                engine.widgets().get_as::<Button>(next).unwrap().get_text(),
                "Finish"
            );
        }
        answer(&mut engine, &mut state, i % 2 == 0);
    }

    assert_eq!(state.score, 5);
    assert!(
        engine.widgets().top_modal().is_some(),
        "the score alert is open"
    );
}

#[test]
fn the_progress_text_comes_from_a_string_resource() {
    let file = pushrod::form::FormFile::from_bytes(app::RESOURCES).unwrap();
    let entry = file.resources.strings.get(strings::PROGRESS.0).unwrap();

    assert_eq!(
        fill_template(
            &entry.value,
            &[("n", "4".to_string()), ("total", "10".to_string())]
        ),
        "Question 4 of 10"
    );
    assert!(file.resources.files.get(files::QUESTIONS.0).is_some());
}

#[test]
fn parse_questions_reads_each_line() {
    let questions = parse_questions("# comment\n\nQ?|2|a|b|c|d\n").unwrap();

    assert_eq!(questions.len(), 1);
    assert_eq!(questions[0].correct, 1);
    assert_eq!(questions[0].answers[3], "d");
}

#[test]
fn parse_questions_names_a_bad_line() {
    assert!(
        parse_questions("Q?|2|a|b")
            .unwrap_err()
            .starts_with("line 1")
    );
    assert!(
        parse_questions("ok|1|a|b|c|d\nQ?|9|a|b|c|d")
            .unwrap_err()
            .starts_with("line 2")
    );
    assert!(parse_questions("Q?|x|a|b|c|d").is_err());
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
