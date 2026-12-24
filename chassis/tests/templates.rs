//! Project templates: each one creates a project that loads, passes `chassis check`, and (run
//! by hand with `--ignored`) builds without a warning.  The New from Template command asks which
//! one, then for the folder.

use std::fs;
use std::path::Path;
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::build::backend::Backend;
use chassis::project::{Template, new_project, new_project_from};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::file_chooser::FileChooser;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// A registry holding the standard widgets.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

#[test]
fn every_template_makes_a_project_that_loads_and_checks() {
    for template in Template::ALL {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("demo");
        let project = new_project_from(&root, &registry(), template).unwrap();
        let names: Vec<_> = project.forms().iter().map(|f| f.name.as_str()).collect();

        assert_eq!(names, template.forms(), "{template:?}");
        assert!(root.join("src/main.rs").is_file());

        for form in template.forms() {
            let module = chassis::project::form_module(form);

            assert!(
                root.join(format!("src/forms/{module}.rs")).is_file(),
                "{template:?}: handler file of {form}"
            );
            assert!(
                root.join(format!("src/generated/{module}_wiring.rs"))
                    .is_file(),
                "{template:?}: wiring of {form}"
            );
        }

        let problems = chassis::cli::check(&project, &registry());

        assert!(problems.is_empty(), "{template:?}: {problems:?}");
    }
}

#[test]
fn the_empty_template_is_what_new_project_makes() {
    let dir = TempDir::new().unwrap();
    let first = new_project(dir.path().join("one"), &registry()).unwrap();
    let second = new_project_from(dir.path().join("one2"), &registry(), Template::Empty).unwrap();

    assert_eq!(first.forms().len(), 1);
    assert_eq!(first.forms()[0].name, second.forms()[0].name);
    assert_eq!(
        fs::read_to_string(first.root().join("src/main.rs")).unwrap(),
        fs::read_to_string(second.root().join("src/main.rs"))
            .unwrap()
            .replace("one2", "one")
    );
}

#[test]
fn the_dialog_templates_wire_their_buttons() {
    let cases = [
        (
            Template::Dialog,
            "main_window",
            "on_open_dialog_button_clicked",
        ),
        (Template::Dialog, "dialog_window", "on_ok_button_clicked"),
        (
            Template::Contacts,
            "main_window",
            "on_new_contact_button_clicked",
        ),
        (Template::Contacts, "contact_dialog", "on_ok_button_clicked"),
        (
            Template::Windows,
            "main_window",
            "on_show_palette_button_clicked",
        ),
        (Template::Windows, "palette", "on_close_button_clicked"),
    ];

    for (template, module, handler) in cases {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("demo");

        new_project_from(&root, &registry(), template).unwrap();

        let wiring =
            fs::read_to_string(root.join(format!("src/generated/{module}_wiring.rs"))).unwrap();

        assert!(wiring.contains(handler), "{template:?}: {wiring}");
    }
}

#[test]
fn templates_have_names_and_descriptions() {
    for template in Template::ALL {
        assert!(!template.label().is_empty());
        assert!(template.description().ends_with('.'));
    }

    assert_eq!(Template::ALL[0], Template::Empty);
}

/// Builds a template's project with `cargo`, using this workspace's Pushrod in place of the
/// published release, and fails on an error or a warning of the project's own.
fn builds_without_warnings(template: Template, name: &str) {
    builds_on(template, name, None);
}

/// Builds a template's project as [`builds_without_warnings`] does, after choosing a backend
/// as the toolbar does (`None` keeps the new project's SDL2).
fn builds_on(template: Template, name: &str, backend: Option<Backend>) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join(name);

    let mut project = new_project_from(&root, &registry(), template).unwrap();

    if let Some(backend) = backend {
        project.set_backend(backend).unwrap();
    }

    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let workspace = workspace.canonicalize().unwrap();
    let mut manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

    manifest.push_str(&format!(
        "\n[patch.crates-io]\n\
         pushrod = {{ path = {:?} }}\n\
         pushrod-widgets = {{ path = {:?} }}\n\
         pushrod-sdl2 = {{ path = {:?} }}\n\
         pushrod-sdl3 = {{ path = {:?} }}\n\
         \n[workspace]\n",
        workspace,
        workspace.join("pushrod-widgets"),
        workspace.join("pushrod-sdl2"),
        workspace.join("pushrod-sdl3"),
    ));
    fs::write(root.join("Cargo.toml"), manifest).unwrap();

    let output = std::process::Command::new(env!("CARGO"))
        .args(["build", "--message-format", "short"])
        .current_dir(&root)
        .env(
            "CARGO_TARGET_DIR",
            workspace.join("target/chassis-new-project"),
        )
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let own_warnings: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("src/") && line.contains("warning"))
        .collect();

    assert!(
        output.status.success(),
        "{template:?} does not build:\n{stderr}"
    );
    assert!(
        own_warnings.is_empty(),
        "{template:?} has warnings:\n{stderr}"
    );
}

#[test]
#[ignore = "builds a whole crate; run by hand with --ignored"]
fn the_dialog_template_builds_without_edits() {
    builds_without_warnings(Template::Dialog, "dialogapp");
}

#[test]
#[ignore = "builds a whole crate; run by hand with --ignored"]
fn the_contacts_template_builds_without_edits() {
    builds_without_warnings(Template::Contacts, "contactsapp");
}

#[test]
#[ignore = "builds a whole crate; run by hand with --ignored"]
fn the_windows_template_builds_without_edits() {
    builds_without_warnings(Template::Windows, "windowsapp");
}

#[test]
#[ignore = "builds a whole crate and SDL3 from source (CMake); run by hand with --ignored"]
fn the_templates_build_on_sdl3() {
    builds_on(Template::Empty, "emptysdl3", Some(Backend::Sdl3));
    builds_on(Template::Dialog, "dialogsdl3", Some(Backend::Sdl3));
    builds_on(Template::Windows, "windowssdl3", Some(Backend::Sdl3));
}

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

/// Runs New from Template, picks the template at `choice`, and names the folder `demo`.
fn create_from_choice(choice: usize) -> (TempDir, Engine<ChassisState>, ChassisState) {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    state.folder = dir.path().to_path_buf();
    assert!(engine.trigger_action(state.action(Command::NewFromTemplate).unwrap()));
    settle(&mut engine, &mut state);

    let button = alert_button(&mut engine, choice);

    click(&mut engine, &mut state, button);

    if choice < Template::ALL.len() {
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
            .set_text("demo");
        click(&mut engine, &mut state, parts.buttons[0]);
    }

    (dir, engine, state)
}

#[test]
fn new_from_template_asks_for_the_template_then_the_folder() {
    for (choice, template) in Template::ALL.into_iter().enumerate() {
        let (dir, _engine, state) = create_from_choice(choice);
        let project = state.project.as_ref().expect("the project opened");
        let names: Vec<_> = project.forms().iter().map(|f| f.name.as_str()).collect();

        assert_eq!(names, template.forms(), "{template:?}");
        assert!(dir.path().join("demo/demo.prsc").is_file());
    }
}

#[test]
fn cancelling_the_template_choice_creates_nothing() {
    let (dir, mut engine, state) = create_from_choice(Template::ALL.len());

    assert!(state.project.is_none());
    assert!(engine.widgets().top_modal().is_none());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn the_command_is_in_the_file_menu_and_always_available() {
    assert_eq!(Command::NewFromTemplate.label(), "New from Template…");
    assert_eq!(Command::NewFromTemplate.category(), "File");
}
