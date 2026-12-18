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

//! Tests for widget names: which are refused and why, and renaming a widget with its constant
//! and handlers, its undo, and Save, driven headless.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::handlers;
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::grid::NAME;
use chassis::inspector::names::{check_name, rename_functions, taken};
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::text_field::TextField;
use tempfile::TempDir;

/// The OK button's object.
const OK: u32 = 1;

/// The Cancel button's object.
const CANCEL: u32 = 2;

/// The object of a button with no name.
const UNNAMED: u32 = 3;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The form's wiring.
const WIRING: &str = "src/generated/main_window_wiring.rs";

/// The generated IDs.
const IDS: &str = "src/generated/ids.rs";

/// A handler file with two handlers of the OK button, one of Cancel, and a helper.
const CODE: &str = "\
use crate::AppState;
use pushrod::engine::Ui;

pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // on_ok_button_clicked saves
    save();
}

pub fn on_ok_button_focus_gained(state: &mut AppState, ui: &mut Ui<'_, AppState>, focused: bool) {
    save();
}

pub fn on_cancel_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    save();
}

fn save() {}
";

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
    /// Opens a project with three buttons on its form and the given handler file.
    fn new(code: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for number in [OK, CANCEL, UNNAMED] {
            let mut widget = ObjectRecord::new("pushrod.button");

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);
            widget
                .properties
                .push(Property::named("text", FormValue::Text("Button".into())));
            assert_eq!(file.add_object(Some(0), widget), number);
        }

        file.add_symbol(SymbolKind::Id, OK, "OkButton");
        file.add_symbol(SymbolKind::Id, CANCEL, "CancelButton");
        resources::add(&mut file, ResourceKind::Forms, "Other").unwrap();
        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), code).unwrap();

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

    /// Selects a widget on the surface.
    fn select(&mut self, object: u32) {
        let id = self.state.designer.form().unwrap().id(object).unwrap();

        self.engine.widgets().set_design_selection(&[id]);
        self.settle();
    }

    /// Selects a widget and gives it a name in the inspector.
    fn rename(&mut self, object: u32, name: &str) {
        self.select(object);

        let grid = self.state.ids.inspector.grid;

        self.engine
            .widgets()
            .get_as_mut::<PropertyGrid>(grid)
            .unwrap()
            .set_value(NAME, PropertyValue::Text(name.to_string()));
        self.settle();
    }

    /// The inspector's property grid.
    fn grid(&mut self) -> &PropertyGrid {
        let grid = self.state.ids.inspector.grid;

        self.engine.widgets().get_as::<PropertyGrid>(grid).unwrap()
    }

    /// The name the inspector shows.
    fn shown_name(&mut self) -> String {
        match self.grid().value(NAME) {
            Some(PropertyValue::Text(name)) => name.clone(),
            other => panic!("no name: {other:?}"),
        }
    }

    /// A widget's name in the resource file.
    fn name(&self, object: u32) -> Option<String> {
        let file = self.state.resources.as_ref().unwrap();

        file.symbols
            .iter()
            .find(|s| s.id == object)
            .map(|s| s.name.clone())
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        self.engine.trigger_action(action);
        self.settle();
    }

    /// The code in the editor.
    fn code(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .text()
    }

    /// The steps on the designer's undo stack.
    fn steps(&self) -> usize {
        self.engine.undo_stack().undo_len()
    }

    /// Clicks a point.
    fn click(&mut self, position: Point) {
        let (button, clicks) = (MouseButton::Left, 1);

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

        self.settle();
    }

    /// Clicks the name in the inspector, types another over it, and presses Return.
    fn type_name(&mut self, name: &str) {
        let grid = self.state.ids.inspector.grid;
        let cell = self.grid().value_rect(NAME).unwrap();
        let origin = self.engine.widgets().absolute_origin(grid);

        if self.grid().editing().is_none() {
            self.click(point(origin.x + cell.x + 8, origin.y + cell.y + 8));
        }

        let editor = self.grid().editor().unwrap();

        self.engine
            .widgets()
            .get_as_mut::<TextField>(editor)
            .unwrap()
            .set_text(name);

        for event in [
            InputEvent::KeyDown {
                key: Key::Return,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            InputEvent::KeyUp {
                key: Key::Return,
                modifiers: Modifiers::empty(),
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// A file of the project.
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.join(file)).unwrap()
    }
}

/// [`CODE`] with the OK button's two handlers renamed, and nothing else.
fn renamed_code(widget: &str) -> String {
    CODE.replace("fn on_ok_button_", &format!("fn on_{widget}_"))
}

#[test]
fn names_are_upper_camel_case_and_unique_as_constants() {
    let taken = vec!["CancelButton".to_string(), "NAME_FIELD".to_string()];

    for name in ["OkButton", "Ok", "Field2", "Self", "Type"] {
        assert_eq!(check_name(name, &taken), Ok(()), "{name}");
    }

    for name in [
        "",
        "okButton",
        "ok_button",
        "OK_BUTTON",
        "2Fields",
        "Ok Button",
        "Ok-Button",
        "Öffnen",
        "Größe",
        "fn",
    ] {
        let reason = check_name(name, &taken).unwrap_err().to_string();

        assert!(reason.contains("use a capital letter"), "{name}: {reason}");
    }

    assert_eq!(
        check_name("CancelButton", &taken).unwrap_err().to_string(),
        "Another widget on this form is named CancelButton"
    );
    assert_eq!(
        check_name("NameField", &taken).unwrap_err().to_string(),
        "NameField and NAME_FIELD would both be the constant NAME_FIELD"
    );
}

#[test]
fn a_rename_takes_the_constant_the_handlers_and_the_wiring_along() {
    let mut fixture = Fixture::new(CODE);

    fixture.rename(OK, "SaveButton");

    assert_eq!(fixture.name(OK).as_deref(), Some("SaveButton"));
    assert_eq!(fixture.shown_name(), "SaveButton");
    assert_eq!(fixture.code(), renamed_code("save_button"));
    assert_eq!(fixture.state.message, "");
    assert!(fixture.state.status.modified);

    let form = fixture.state.designer.form().unwrap();
    let widget = form.id(OK).unwrap();

    assert_eq!(form.named("SaveButton"), Some(widget));
    assert_eq!(form.named("OkButton"), None);
    // Nothing is written before Save.
    assert_eq!(fixture.read(FILE), CODE);

    fixture.run(Command::Save);

    assert_eq!(fixture.read(FILE), renamed_code("save_button"));
    assert!(
        fixture
            .read(IDS)
            .contains("SAVE_BUTTON: FormIndex = FormIndex(1)")
    );
    assert!(!fixture.read(IDS).contains("OK_BUTTON"));

    let wiring = fixture.read(WIRING);

    assert!(wiring.contains("ids::main_window::SAVE_BUTTON"));
    assert!(wiring.contains("engine.on_click(id, on_save_button_clicked)"));
    assert!(wiring.contains("engine.on_focus_change(id, on_save_button_focus_gained)"));
    assert!(wiring.contains("engine.on_click(id, on_cancel_button_clicked)"));
    assert!(!wiring.to_lowercase().contains("ok_button"));
    // The saved project opens again.
    open_project(&fixture.root).unwrap();
}

#[test]
fn a_rename_is_one_undo_step() {
    let mut fixture = Fixture::new(CODE);
    let steps = fixture.steps();

    fixture.rename(OK, "SaveButton");
    assert_eq!(fixture.steps(), steps + 1);

    fixture.run(Command::Undo);

    assert_eq!(fixture.name(OK).as_deref(), Some("OkButton"));
    assert_eq!(fixture.shown_name(), "OkButton");
    assert_eq!(fixture.code(), CODE);

    fixture.run(Command::Redo);

    assert_eq!(fixture.name(OK).as_deref(), Some("SaveButton"));
    assert_eq!(fixture.code(), renamed_code("save_button"));
}

#[test]
fn a_handler_added_after_the_rename_follows_its_undo() {
    let mut fixture = Fixture::new(CODE);

    fixture.rename(OK, "SaveButton");
    handlers::open(&mut fixture.state, &mut fixture.engine, OK, "KeyPressed").unwrap();
    fixture.settle();
    assert!(fixture.code().contains("fn on_save_button_key_pressed"));

    fixture.state.editor.select(EditorTab::Designer);
    chassis::code::view::switched(&mut fixture.state, &mut fixture.engine);
    fixture.run(Command::Undo);

    let code = fixture.code();

    assert!(code.contains("fn on_ok_button_key_pressed"), "{code}");
    assert!(!code.contains("save_button"), "{code}");
}

#[test]
fn undo_with_another_form_open_changes_the_right_code() {
    let mut fixture = Fixture::new(CODE);

    fixture.rename(OK, "SaveButton");
    app::open_resource(
        &mut fixture.state,
        &mut fixture.engine,
        ResourceKind::Forms,
        "Other",
    );
    fixture.settle();
    fixture.run(Command::Undo);

    assert_eq!(fixture.name(OK).as_deref(), Some("OkButton"));
    assert!(!fixture.code().contains("on_ok_button"));

    app::open_resource(
        &mut fixture.state,
        &mut fixture.engine,
        ResourceKind::Forms,
        "MainWindow",
    );
    fixture.settle();
    assert_eq!(fixture.code(), CODE);
}

#[test]
fn a_rename_keeps_unsaved_code_and_its_lines_stay_read_only() {
    let mut fixture = Fixture::new(CODE);
    let id = fixture.state.ids.code;

    handlers::open(&mut fixture.state, &mut fixture.engine, OK, "Clicked").unwrap();
    fixture.settle();
    fixture
        .engine
        .dispatch(InputEvent::Text("typed();".into()), &mut fixture.state);
    fixture.settle();
    assert!(fixture.code().contains("typed();"));

    fixture.rename(OK, "SaveButton");

    assert!(fixture.code().contains("typed();"));

    let code = fixture.code();
    let editor = fixture.engine.widgets().get_as::<CodeEditor>(id).unwrap();

    assert!(
        editor
            .guarded_ranges()
            .iter()
            .any(|(_, range)| code[range.clone()].contains("on_save_button_clicked"))
    );
    // The code's own undo cannot bring the old handler names back.
    assert_eq!(fixture.state.code.history(), (false, false));
}

#[test]
fn typed_names_that_are_refused_are_marked_with_the_reason() {
    let mut fixture = Fixture::new(CODE);

    fixture.select(OK);

    let steps = fixture.steps();

    for (name, reason) in [
        ("ok_button", "use a capital letter"),
        ("CancelButton", "Another widget on this form is named"),
        ("CANCELButton", ""),
    ] {
        fixture.type_name(name);

        if reason.is_empty() {
            continue;
        }

        assert!(
            fixture.state.message.contains(reason),
            "{name}: {}",
            fixture.state.message
        );
        assert_eq!(fixture.grid().invalid(), Some(NAME));
        // The field stays open, to correct the name.
        assert_eq!(fixture.grid().editing(), Some(NAME));
        assert_eq!(fixture.name(OK).as_deref(), Some("OkButton"));
        assert_eq!(fixture.steps(), steps);
        assert_eq!(fixture.code(), CODE);
    }

    // The last one is a name of its own: CANCELBUTTON, not CANCEL_BUTTON.
    assert_eq!(fixture.name(OK).as_deref(), Some("CANCELButton"));
    assert_eq!(fixture.grid().invalid(), None);
    assert_eq!(fixture.state.message, "");
}

#[test]
fn a_function_in_the_way_refuses_the_name() {
    let code = format!("{CODE}\npub fn on_save_button_clicked() {{}}\n");
    let mut fixture = Fixture::new(&code);

    fixture.rename(OK, "SaveButton");

    assert_eq!(
        fixture.state.message,
        "main_window.rs already has on_save_button_clicked: rename or remove it first"
    );
    assert_eq!(fixture.name(OK).as_deref(), Some("OkButton"));
    assert_eq!(fixture.shown_name(), "OkButton");
    assert_eq!(fixture.code(), code);

    // Another event of the same registration method would also be in the way.
    let code = format!("{CODE}\npub fn on_save_button_focus_lost() {{}}\n");
    let mut fixture = Fixture::new(&code);

    fixture.rename(OK, "SaveButton");
    assert!(fixture.state.message.contains("on_save_button_focus_lost"));
}

#[test]
fn a_widget_takes_over_handlers_left_for_its_new_name() {
    let code = format!("{CODE}\npub fn on_save_button_key_pressed() {{}}\n");
    let mut fixture = Fixture::new(&code);

    fixture.rename(OK, "SaveButton");
    assert_eq!(fixture.name(OK).as_deref(), Some("SaveButton"));

    // Undo leaves them their name.
    fixture.run(Command::Undo);
    assert_eq!(fixture.code(), code);
}

#[test]
fn code_with_syntax_errors_refuses_a_rename() {
    let mut fixture = Fixture::new(CODE);
    let id = fixture.state.ids.code;

    handlers::open(&mut fixture.state, &mut fixture.engine, OK, "Clicked").unwrap();
    fixture.settle();
    fixture
        .engine
        .dispatch(InputEvent::Text("{".into()), &mut fixture.state);
    fixture.settle();

    let broken = fixture.code();
    let guards = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .unwrap()
            .guarded_ranges()
            .len()
    };
    let guarded = guards(&mut fixture);

    fixture.rename(OK, "SaveButton");

    assert_eq!(
        fixture.state.message,
        "Fix the syntax errors in main_window.rs, then rename the widget"
    );
    assert_eq!(fixture.name(OK).as_deref(), Some("OkButton"));
    assert_eq!(fixture.code(), broken);
    assert_eq!(guards(&mut fixture), guarded);
}

#[test]
fn an_unnamed_widget_gets_a_name_and_undo_takes_it_away() {
    let mut fixture = Fixture::new(CODE);

    fixture.rename(UNNAMED, "HelpButton");
    assert_eq!(fixture.name(UNNAMED).as_deref(), Some("HelpButton"));
    assert_eq!(fixture.code(), CODE);

    fixture.run(Command::Undo);
    assert_eq!(fixture.name(UNNAMED), None);
}

#[test]
fn the_form_is_not_renamed_in_the_inspector() {
    let mut fixture = Fixture::new(CODE);

    fixture.engine.widgets().set_design_selection(&[]);
    fixture.settle();

    assert!(fixture.grid().property(NAME).unwrap().read_only);
}

#[test]
fn code_still_using_an_old_name_is_pointed_out() {
    let code = CODE.replace(
        "fn save() {}",
        "fn save() {\n    let _ = ids::OK_BUTTON;\n}",
    );
    let mut fixture = Fixture::new(&code);

    fixture.rename(OK, "SaveButton");

    assert_eq!(fixture.name(OK).as_deref(), Some("SaveButton"));
    assert_eq!(
        fixture.state.message,
        "Line 18 of main_window.rs still uses OK_BUTTON"
    );
    // Function bodies are the developer's.
    assert!(fixture.code().contains("ids::OK_BUTTON"));
}

#[test]
fn functions_are_renamed_all_at_once() {
    let [a, b, c] = ["a", "b", "c"].map(str::to_string);

    // A new name may be another's old one.
    assert_eq!(
        rename_functions("fn a() { b() }\nfn b() {}\n", &[(&a, &b), (&b, &c)]),
        "fn b() { b() }\nfn c() {}\n"
    );
    // A function that stays keeps its name to itself.
    assert_eq!(
        rename_functions("fn a() {}\nfn b() {}\n", &[(&a, &b)]),
        "fn a() {}\nfn b() {}\n"
    );
}

#[test]
fn names_on_other_forms_are_not_taken() {
    let fixture = Fixture::new(CODE);
    let file = fixture.state.resources.as_ref().unwrap();
    let other = file.form("Other").unwrap().root;

    assert_eq!(taken(file, 0, OK), ["CancelButton"]);
    assert!(taken(file, other, u32::MAX).is_empty());
}
