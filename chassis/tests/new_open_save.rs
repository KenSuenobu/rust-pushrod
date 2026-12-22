//! New, Open, and Save in the main window: the file choosers, the unsaved mark in the title and
//! status bar, and the alert that asks to save before a change is thrown away.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OPEN_FILTER, WINDOW_H, WINDOW_W};
use chassis::project::new_project;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    settle(engine, state);

    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

fn resource_field(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    let parts = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .fields();

    engine
        .widgets()
        .get_as::<Text>(parts[0])
        .unwrap()
        .get_text()
        .to_string()
}

/// Opens a new project named `hello` in a temporary folder, as Open would.
fn with_project(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("hello");
    let project = new_project(&root, &app::registry()).unwrap();

    app::set_project(state, engine, project);
    settle(engine, state);
    (dir, root)
}

/// Returns the open alert's button, by index.
fn alert_button(engine: &mut Engine<ChassisState>, index: usize) -> WidgetId {
    let alert = engine.widgets().top_modal().expect("an alert is open");

    engine
        .widgets()
        .get_as::<Alert>(alert)
        .expect("the dialog is an alert")
        .typed_parts()
        .buttons[index]
}

#[test]
fn opening_a_project_names_it_in_the_title_and_status_bar() {
    let (mut engine, mut state) = start();

    assert_eq!(engine.window_title(), Some("Chassis"));

    let _dir = with_project(&mut engine, &mut state);

    assert_eq!(engine.window_title(), Some("Chassis — hello.prsc"));
    assert_eq!(resource_field(&mut engine, &state), "hello.prsc");
    assert_eq!(state.status.form.as_ref().unwrap().name, "MainWindow");
    assert!(state.context().project_open);
}

#[test]
fn unsaved_changes_show_in_the_title_and_status_bar_until_saved() {
    let (mut engine, mut state) = start();
    let (_dir, root) = with_project(&mut engine, &mut state);

    app::set_modified(&mut state, &mut engine, true);
    settle(&mut engine, &mut state);
    assert_eq!(engine.window_title(), Some("Chassis — hello.prsc *"));
    assert_eq!(resource_field(&mut engine, &state), "hello.prsc *");

    // A string added in memory is written by Save, and the IDs are regenerated.
    state
        .resources
        .as_mut()
        .unwrap()
        .resources
        .strings
        .add("GREETING", "Hello".to_string())
        .unwrap();
    run(&mut engine, &mut state, Command::Save);

    assert_eq!(engine.window_title(), Some("Chassis — hello.prsc"));
    assert_eq!(resource_field(&mut engine, &state), "hello.prsc");
    assert_eq!(state.message, "Saved hello.prsc");

    let ids = std::fs::read_to_string(root.join("src/generated/ids.rs")).unwrap();

    assert!(ids.contains("GREETING"));
}

#[test]
fn nothing_is_marked_modified_without_a_project() {
    let (mut engine, mut state) = start();

    app::set_modified(&mut state, &mut engine, true);
    assert!(!state.status.modified);
    assert_eq!(engine.window_title(), Some("Chassis"));
}

#[test]
fn closing_without_changes_closes_at_once() {
    let (mut engine, mut state) = start();
    let _dir = with_project(&mut engine, &mut state);

    engine.dispatch(InputEvent::Quit, &mut state);

    assert!(!engine.is_running());
    assert!(engine.widgets().top_modal().is_none());
}

#[test]
fn closing_with_changes_asks_to_save_and_cancel_keeps_the_window() {
    let (mut engine, mut state) = start();
    let _dir = with_project(&mut engine, &mut state);

    app::set_modified(&mut state, &mut engine, true);
    engine.dispatch(InputEvent::Quit, &mut state);
    settle(&mut engine, &mut state);

    assert!(engine.is_running(), "the window stays open while it asks");
    assert!(state.confirming);

    // A second close while the alert is open does not open another alert.
    let alert = engine.widgets().top_modal().unwrap();

    engine.dispatch(InputEvent::Quit, &mut state);
    assert_eq!(engine.widgets().top_modal(), Some(alert));

    let cancel = alert_button(&mut engine, 2);

    click(&mut engine, &mut state, cancel);
    assert!(engine.is_running());
    assert!(state.status.modified, "the changes are still there");
    assert!(!state.confirming);
}

#[test]
fn closing_with_changes_and_dont_save_closes_without_saving() {
    let (mut engine, mut state) = start();
    let (_dir, root) = with_project(&mut engine, &mut state);
    let before = std::fs::read(root.join("hello.prsc")).unwrap();

    state
        .resources
        .as_mut()
        .unwrap()
        .resources
        .strings
        .add("UNSAVED", "Lost".to_string())
        .unwrap();
    app::set_modified(&mut state, &mut engine, true);
    engine.dispatch(InputEvent::Quit, &mut state);
    settle(&mut engine, &mut state);

    let dont_save = alert_button(&mut engine, app::DISCARD_CHOICE);

    click(&mut engine, &mut state, dont_save);
    assert!(!engine.is_running());
    assert_eq!(std::fs::read(root.join("hello.prsc")).unwrap(), before);
}

#[test]
fn closing_with_changes_and_save_saves_then_closes() {
    let (mut engine, mut state) = start();
    let (_dir, root) = with_project(&mut engine, &mut state);

    state
        .resources
        .as_mut()
        .unwrap()
        .resources
        .strings
        .add("KEPT", "Saved".to_string())
        .unwrap();
    app::set_modified(&mut state, &mut engine, true);
    engine.dispatch(InputEvent::Quit, &mut state);
    settle(&mut engine, &mut state);

    let save = alert_button(&mut engine, app::SAVE_CHOICE);

    click(&mut engine, &mut state, save);
    assert!(!engine.is_running());

    let reopened = chassis::project::open_project(&root).unwrap();

    assert_eq!(reopened.resource_counts().strings, 1);
}

#[test]
fn quit_without_changes_ends_chassis_at_once() {
    let (mut engine, mut state) = start();
    let _dir = with_project(&mut engine, &mut state);

    run(&mut engine, &mut state, Command::Quit);

    assert!(!engine.is_running());
    assert!(engine.widgets().top_modal().is_none());
}

#[test]
fn quit_with_changes_asks_to_save_first() {
    let (mut engine, mut state) = start();
    let _dir = with_project(&mut engine, &mut state);

    app::set_modified(&mut state, &mut engine, true);
    run(&mut engine, &mut state, Command::Quit);

    assert!(engine.is_running(), "Chassis stays open while it asks");
    assert!(state.confirming);

    let cancel = alert_button(&mut engine, 2);

    click(&mut engine, &mut state, cancel);
    assert!(engine.is_running());
    assert!(state.status.modified, "the changes are still there");

    run(&mut engine, &mut state, Command::Quit);

    let dont_save = alert_button(&mut engine, app::DISCARD_CHOICE);

    click(&mut engine, &mut state, dont_save);
    assert!(!engine.is_running());
}

#[test]
fn open_lists_cargo_toml_files() {
    let (mut engine, mut state) = start();

    run(&mut engine, &mut state, Command::Open);

    let chooser = engine.widgets().top_modal().unwrap();
    let parts = engine
        .widgets()
        .get_as::<FileChooser>(chooser)
        .unwrap()
        .typed_parts();

    assert_eq!(
        engine
            .widgets()
            .get_as::<FileChooser>(chooser)
            .unwrap()
            .mode(),
        FileChooserMode::Open
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(parts.filter)
            .unwrap()
            .text(),
        OPEN_FILTER
    );
}

#[test]
fn new_asks_for_a_folder_name_and_creates_the_project_there() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    state.folder = dir.path().to_path_buf();
    run(&mut engine, &mut state, Command::New);

    let chooser = engine.widgets().top_modal().unwrap();
    let parts = engine
        .widgets()
        .get_as::<FileChooser>(chooser)
        .unwrap()
        .typed_parts();

    assert_eq!(
        engine
            .widgets()
            .get_as::<FileChooser>(chooser)
            .unwrap()
            .mode(),
        FileChooserMode::Save
    );

    engine
        .widgets()
        .get_as_mut::<TextField>(parts.name)
        .unwrap()
        .set_text("greeter");
    click(&mut engine, &mut state, parts.buttons[0]);

    assert!(engine.widgets().top_modal().is_none());
    assert!(dir.path().join("greeter/greeter.prsc").is_file());
    assert_eq!(engine.window_title(), Some("Chassis — greeter.prsc"));
    assert_eq!(state.project.as_ref().unwrap().package().name, "greeter");
    assert_eq!(
        state.folder.canonicalize().unwrap(),
        dir.path().canonicalize().unwrap()
    );
}

#[test]
fn new_with_unsaved_changes_asks_first() {
    let (mut engine, mut state) = start();
    let _dir = with_project(&mut engine, &mut state);

    app::set_modified(&mut state, &mut engine, true);
    run(&mut engine, &mut state, Command::New);

    let dialog = engine.widgets().top_modal().unwrap();

    assert!(engine.widgets().get_as::<Alert>(dialog).is_some());

    // Don't Save goes on to the file chooser.
    let dont_save = alert_button(&mut engine, app::DISCARD_CHOICE);

    click(&mut engine, &mut state, dont_save);

    let dialog = engine.widgets().top_modal().unwrap();

    assert!(engine.widgets().get_as::<FileChooser>(dialog).is_some());
}

#[test]
fn a_failed_new_project_is_reported() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    // A file already has the name, so no project folder can be made there.
    std::fs::write(dir.path().join("taken"), "keep").unwrap();
    state.folder = dir.path().to_path_buf();
    run(&mut engine, &mut state, Command::New);

    let chooser = engine.widgets().top_modal().unwrap();
    let parts = engine
        .widgets()
        .get_as::<FileChooser>(chooser)
        .unwrap()
        .typed_parts();

    engine
        .widgets()
        .get_as_mut::<TextField>(parts.name)
        .unwrap()
        .set_text("taken");
    click(&mut engine, &mut state, parts.buttons[0]);

    assert!(state.project.is_none());
    assert!(
        state
            .message
            .starts_with("The project could not be created"),
        "{}",
        state.message
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("taken")).unwrap(),
        "keep"
    );

    let dialog = engine.widgets().top_modal().unwrap();

    assert!(engine.widgets().get_as::<Alert>(dialog).is_some());
}

#[test]
fn dialogs_float_over_the_window_without_moving_it() {
    let (mut engine, mut state) = start();
    let status_y = engine.widgets().absolute_origin(state.ids.status_bar).y;

    run(&mut engine, &mut state, Command::Open);

    let chooser = engine.widgets().top_modal().unwrap();
    let origin = engine.widgets().absolute_origin(chooser);
    let extent = engine.widgets().get(chooser).unwrap().get_size();

    assert_eq!(
        engine.widgets().absolute_origin(state.ids.status_bar).y,
        status_y,
        "the status bar stays at the bottom"
    );
    assert_eq!(origin.x + extent.w as i32 / 2, WINDOW_W as i32 / 2);
    assert_eq!(origin.y + extent.h as i32 / 2, WINDOW_H as i32 / 2);
}
