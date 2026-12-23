// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Tests for creating and opening handlers: double-clicks, stubs that compile, one handler per
//! event, and undo, driven headless.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::handlers::{self, Opened, body_caret, callback_params, stub};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use tempfile::TempDir;

/// The stubs under test, as committed, so they are compiled with their wiring.
/// `CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test handlers` rewrites the three files.  They are
/// not formatted: a stub's empty line is where the caret goes.
#[rustfmt::skip]
#[allow(unused_variables)]
#[path = "stubs/forms/mod.rs"]
mod forms;

/// The wiring generated for the stubs.
#[allow(dead_code)]
#[path = "stubs/generated/mod.rs"]
mod generated;

/// The application state the stubs name.
#[derive(Debug, Default)]
pub struct AppState {}

/// The widgets on the form, as objects 1, 2, and so on: type and name.
const WIDGETS: [(&str, &str); 7] = [
    ("pushrod.button", "OkButton"),
    ("pushrod.button", "CancelButton"),
    ("pushrod.check_box", "Accept"),
    ("pushrod.text_field", "NameField"),
    ("pushrod.slider", "Volume"),
    ("pushrod.list_view", "People"),
    ("pushrod.button", ""),
];

/// The OK button's object.
const OK: u32 = 1;

/// The Cancel button's object.
const CANCEL: u32 = 2;

/// The button with no name.
const UNNAMED: u32 = 7;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The form's wiring.
const WIRING: &str = "src/generated/main_window_wiring.rs";

/// The window with a project open.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The project's folder.
    root: PathBuf,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with [`WIDGETS`] on its form, and its handler file as Chassis made it.
    fn new() -> Self {
        Self::with_code(None)
    }

    /// Opens the project with the given handler file.
    fn with_code(code: Option<&str>) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for (number, (type_name, name)) in (1u32..).zip(WIDGETS) {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);

            if type_name == "pushrod.button" || type_name == "pushrod.check_box" {
                let text = FormValue::Text(name.to_string());

                widget.properties.push(Property::named("text", text));
            }

            assert_eq!(file.add_object(Some(0), widget), number);

            if !name.is_empty() {
                file.add_symbol(SymbolKind::Id, number, name);
            }
        }

        save_project(&mut project, file, &app::registry()).unwrap();

        if let Some(code) = code {
            fs::write(root.join(FILE), code).unwrap();
        }

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            root,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Opens the handler of a widget's event.
    fn open(&mut self, object: u32, event: &str) -> Option<Opened> {
        let opened = handlers::open(&mut self.state, &mut self.engine, object, event);

        self.settle();
        opened
    }

    /// The middle of a widget on the design surface, in window coordinates.
    fn middle(&mut self, object: u32) -> Point {
        let id = self.state.designer.form().unwrap().id(object).unwrap();
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Double-clicks a point.
    fn double_click(&mut self, position: Point) {
        let button = MouseButton::Left;

        for clicks in [1, 2] {
            for event in [
                InputEvent::MouseDown {
                    position,
                    button,
                    clicks,
                },
                InputEvent::MouseUp {
                    position,
                    button,
                    clicks,
                },
            ] {
                self.engine.dispatch(event, &mut self.state);
            }
        }

        self.settle();
    }

    /// Types text.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// The code editor.
    fn editor(&mut self) -> &mut CodeEditor {
        let id = self.state.ids.code;

        self.engine.widgets().get_as_mut::<CodeEditor>(id).unwrap()
    }

    /// The code in the editor.
    fn code(&mut self) -> String {
        self.editor().text()
    }

    /// The line and column of the caret, from 1.
    fn caret(&mut self) -> (usize, usize) {
        let caret = self.state.editor.views().unwrap().code.caret;

        (caret.line, caret.column)
    }

    /// A file of the project.
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }

    /// The text of the guarded ranges, in order.
    fn guarded(&mut self) -> Vec<String> {
        let text = self.code();
        let mut ranges: Vec<_> = self
            .editor()
            .guarded_ranges()
            .iter()
            .map(|(_, range)| range.clone())
            .collect();

        ranges.sort_by_key(|range| range.start);
        ranges.into_iter().map(|r| text[r].to_string()).collect()
    }
}

/// What [`handlers::open`] returns for a new handler.
fn created(name: &str) -> Option<Opened> {
    Some(Opened::Created(name.to_string()))
}

/// What [`handlers::open`] returns for a handler that was there.
fn existing(name: &str) -> Option<Opened> {
    Some(Opened::Existing(name.to_string()))
}

#[test]
fn a_double_click_creates_the_default_handler() {
    let mut f = Fixture::new();
    let before = f.code();
    let at = f.middle(OK);

    f.double_click(at);
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert_eq!(
        f.code(),
        format!(
            "{before}\nuse crate::AppState;\nuse pushrod::engine::Ui;\n\n\
             pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {{\n    \n}}\n"
        )
    );
    // In the empty body, as in the mockup.
    assert_eq!(f.caret(), (8, 5));
    assert_eq!(f.engine.widgets().focused(), Some(f.state.ids.code));
    assert!(f.state.status.modified);

    // The widget is selected, and nothing on the form moved.
    let id = f.state.designer.form().unwrap().id(OK).unwrap();

    assert_eq!(f.engine.widgets().design_selection(), &[id]);
    assert!(!f.state.can_undo);

    // Typing goes into the body.
    f.type_text("run();");
    assert!(f.code().contains("{\n    run();\n}\n"));
}

#[test]
fn an_existing_handler_opens_and_is_never_duplicated() {
    let mut f = Fixture::new();

    assert_eq!(f.open(OK, "Clicked"), created("on_ok_button_clicked"));

    let code = f.code();

    f.run(Command::SwitchTab);
    assert_eq!(f.state.editor.active(), EditorTab::Designer);

    let at = f.middle(OK);

    f.double_click(at);
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert_eq!(f.code(), code);
    assert_eq!(f.open(OK, "Clicked"), existing("on_ok_button_clicked"));
    assert_eq!(f.code(), code);

    // Also after a save.
    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);
    assert_eq!(f.open(OK, "Clicked"), existing("on_ok_button_clicked"));
    assert_eq!(f.code(), code);
}

#[test]
fn a_handler_goes_after_the_widgets_other_handlers() {
    let mut f = Fixture::new();

    f.open(OK, "Clicked");
    f.open(CANCEL, "Clicked");
    f.open(OK, "FocusGained");

    let names: Vec<_> = f
        .state
        .code
        .buffer()
        .unwrap()
        .functions
        .iter()
        .map(|function| function.name.clone())
        .collect();

    assert_eq!(
        names,
        [
            "on_ok_button_clicked",
            "on_ok_button_focus_gained",
            "on_cancel_button_clicked"
        ]
    );
    // The types are imported once, and the functions are a blank line apart.
    assert_eq!(f.code().matches("use crate::AppState;").count(), 1);
    assert!(!f.code().contains("\n\n\n"));
    assert_eq!(f.code().matches("}\n\npub fn").count(), 2);
}

#[test]
fn undo_takes_away_the_stub_and_its_wiring_and_redo_brings_them_back() {
    let mut f = Fixture::new();
    let before = f.code();
    let guards = f.guarded();

    f.open(OK, "Clicked");

    let after = f.code();
    let all = f.guarded();

    assert_eq!(all.len(), guards.len() + 2);
    f.run(Command::Save);
    assert!(f.read(WIRING).contains("on_ok_button_clicked"));

    // One step: the function and the `use` lines.
    f.run(Command::Undo);
    assert_eq!(f.code(), before);
    assert_eq!(f.guarded(), guards);
    f.run(Command::Save);
    assert_eq!(f.read(FILE), before);
    assert!(!f.read(WIRING).contains("on_ok_button_clicked"));

    f.run(Command::Redo);
    assert_eq!(f.code(), after);
    assert_eq!(f.guarded(), all);
    f.run(Command::Save);
    assert!(f.read(WIRING).contains("on_ok_button_clicked"));
}

#[test]
fn the_generated_lines_are_read_only() {
    let mut f = Fixture::new();

    f.open(OK, "Clicked");

    for text in ["on_ok_button", "}\n"] {
        let code = f.code();
        let at = code.rfind(text).unwrap();

        f.editor().set_caret(at);
        f.settle();
        f.type_text("x");
        assert_eq!(f.code(), code, "typed at {text:?}");
    }

    // The `use` lines are the developer's.
    let at = f.code().find("use crate").unwrap();

    f.editor().set_caret(at);
    f.settle();
    f.type_text("pub ");
    assert!(f.code().contains("pub use crate::AppState;"));
}

#[test]
fn guards_fit_each_handler_beside_others() {
    let mut f = Fixture::new();

    f.open(OK, "Clicked");

    let one = f.guarded();

    // After the first handler, whose closing brace is guarded.
    f.open(OK, "KeyPressed");

    let two = f.guarded();

    assert_eq!(two.len(), one.len() + 2);
    assert!(
        two.iter()
            .all(|text| text == "}\n" || text.starts_with("//!") || text.ends_with(") {\n")),
        "{two:?}"
    );

    // Both bodies are open, and so is the line between the handlers.
    f.type_text("a();");
    assert!(f.code().contains("{\n    a();\n}"));

    let first = body_caret(&f.code(), "on_ok_button_clicked").unwrap();

    f.editor().set_caret(first);
    f.settle();
    f.type_text("b();");
    assert!(f.code().contains("{\n    b();\n}"));

    let between = f.code().find("}\n\npub").unwrap() + 2;

    f.editor().set_caret(between);
    f.settle();
    f.type_text("// mine");
    assert!(f.code().contains("}\n// mine\npub"));

    for _ in 0..4 {
        f.run(Command::Undo);
    }

    assert_eq!(f.guarded(), one);

    // The first handler's closing brace is still read-only, at its end too.
    let code = f.code();

    f.editor().set_caret(code.rfind('}').unwrap() + 1);
    f.settle();
    f.type_text("x");
    assert_eq!(f.code(), code);
    f.run(Command::Redo);
    assert_eq!(f.guarded(), two);
}

#[test]
fn two_events_of_one_method_share_a_handler() {
    let mut f = Fixture::new();

    f.open(OK, "FocusGained");

    let code = f.code();

    // A second one could not be wired.
    assert_eq!(
        f.open(OK, "FocusLost"),
        existing("on_ok_button_focus_gained")
    );
    assert_eq!(f.code(), code);
    assert_eq!(
        f.state.message,
        "on_ok_button_focus_gained handles FocusLost too"
    );
    // Another widget has its own.
    assert_eq!(
        f.open(CANCEL, "FocusLost"),
        created("on_cancel_button_focus_lost")
    );
    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);
}

#[test]
fn what_cannot_be_handled_is_refused_with_the_reason() {
    let mut f = Fixture::new();
    let code = f.code();

    for (object, event, reason) in [
        (OK, "KeyReleased", "Engine::on_event"),
        (OK, "Toggled", "OkButton has no Toggled event"),
        (UNNAMED, "Clicked", "Name the widget first"),
    ] {
        assert_eq!(f.open(object, event), None);
        assert!(f.state.message.contains(reason), "{}", f.state.message);
    }

    // The form itself has no default event.
    assert_eq!(handlers::open_default(&mut f.state, &mut f.engine, 0), None);
    assert_eq!(f.state.message, "pushrod.panel has no default event");
    assert_eq!(f.state.editor.active(), EditorTab::Designer);
    assert_eq!(f.code(), code);
    assert!(!f.state.status.modified);
}

#[test]
fn code_with_syntax_errors_gets_no_stub() {
    let broken = "pub fn on_ok_button_clicked() {\n    a();\n}\n";
    let mut f = Fixture::with_code(Some(broken));

    f.open(OK, "Clicked");
    f.type_text("foo((");

    let code = f.code();

    assert_eq!(f.open(CANCEL, "Clicked"), None);
    assert!(f.state.message.contains("syntax errors in main_window.rs"));
    assert_eq!(f.code(), code);
    // A handler that is there still opens.
    assert_eq!(f.open(OK, "Clicked"), existing("on_ok_button_clicked"));
}

#[test]
fn the_developers_imports_are_used() {
    let mut f = Fixture::with_code(Some(
        "use crate::AppState as State;\nuse pushrod::prelude::Ui;\n\nstruct Key;\n",
    ));

    f.open(OK, "KeyPressed");

    let code = f.code();

    assert!(
        code.contains(
            "pub fn on_ok_button_key_pressed(state: &mut State, ui: &mut Ui<'_, State>, \
             key: pushrod::input::Key, modifiers: Modifiers) {"
        ),
        "{code}"
    );
    assert!(code.contains("Ui;\nuse pushrod::input::Modifiers;\n\nstruct Key;"));
}

#[test]
fn the_caret_goes_to_the_first_code_of_the_body() {
    let caret = |source: &str| {
        let at = body_caret(source, "f").unwrap();

        format!("{}|{}", &source[..at], &source[at..])
    };

    assert_eq!(caret("fn f() {\n    \n}\n"), "fn f() {\n    |\n}\n");
    assert_eq!(caret("fn f() {\n\n    a();\n}"), "fn f() {\n\n    |a();\n}");
    assert_eq!(caret("fn f() {\n}"), "fn f() {|\n}");
    assert_eq!(caret("fn f() {}"), "fn f() {|}");
    assert!(body_caret("fn g() {}", "f").is_none());
}

#[test]
fn every_wired_event_has_known_parameters() {
    let registry = app::registry();

    for type_name in registry.names() {
        for event in registry.all_events(type_name).unwrap() {
            if let Some(callback) = event.callback {
                assert!(
                    callback_params(callback).is_some(),
                    "{type_name} {}: {callback}",
                    event.name
                );
            }
        }
    }

    assert!(callback_params("on_unheard_of").is_none());
    assert!(stub("", "f", &[]).0.starts_with("pub fn f(state: "));
}

/// Adds a handler for each registration method and saves, then compares the handler file, the
/// wiring, and the IDs with the committed ones, which this test crate compiles.
#[test]
fn the_stubs_and_their_wiring_compile() {
    let mut f = Fixture::new();

    for (object, event) in [
        (OK, "Clicked"),
        (OK, "FocusGained"),
        (OK, "PointerEntered"),
        (OK, "PointerPressed"),
        (OK, "PointerReleased"),
        (OK, "KeyPressed"),
        (3, "Toggled"),
        (4, "TextChanged"),
        (4, "EditingFinished"),
        (5, "ValueChanged"),
        (6, "SelectionChanged"),
        (6, "Activated"),
    ] {
        assert!(
            matches!(f.open(object, event), Some(Opened::Created(_))),
            "{event}: {}",
            f.state.message
        );
    }

    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);

    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stubs");

    for file in [FILE, WIRING, "src/generated/ids.rs"] {
        let path = committed.join(file.trim_start_matches("src/"));
        let text = f.read(file);

        if std::env::var_os("CHASSIS_BLESS").is_some() {
            fs::write(&path, &text).unwrap();
        }

        assert_eq!(fs::read_to_string(&path).unwrap(), text, "{file}");
    }

    // Registering them is what a new project's `main` does.
    let mut engine: Engine<AppState> = Engine::new(size(640, 480), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine
        .load_form(f.state.resources.as_ref().unwrap(), "MainWindow")
        .unwrap();

    generated::main_window_wiring::wire(&mut engine, &form);
}
