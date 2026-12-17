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

//! Tests for the Code tab: the read-only generated lines, the caret selecting widgets, the
//! commands while code is edited, and saving handler files, driven headless.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::view::{self, function_at, guarded_lines};
use chassis::commands::Command;
use chassis::editor_tabs::EditorTab;
use chassis::inspector::InspectorTab;
use chassis::project::{Project, new_project, open_project, save_project};
use chassis::project_drawer::ResourceKind;
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The handler file of the first form: a handler for each button, and a helper of the
/// developer's own.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    state.save();
}

fn helper() {
    ready();
}

pub fn on_cancel_button_clicked(state: &mut crate::AppState) {
    state.close();
}
";

/// The OK button's object in the project's first form.
const OK: u32 = 1;

/// The first form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// Creates a project with an OK and a Cancel button on `MainWindow`, an empty form `Other`, and
/// [`SOURCE`] as the first form's handler file.
fn sample(dir: &Path) -> PathBuf {
    let root = dir.join("sample-app");
    let mut project = new_project(&root, &app::registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    for (number, name) in [(OK, "OkButton"), (OK + 1, "CancelButton")] {
        let mut button = ObjectRecord::new("pushrod.button");

        (button.x, button.y) = (20, 40 * number as i32);
        (button.width, button.height) = (90, 28);
        button
            .properties
            .push(Property::named("text", FormValue::Text(name.to_string())));
        assert_eq!(file.add_object(Some(0), button), number);
        file.add_symbol(SymbolKind::Id, number, name);
    }

    let mut other = ObjectRecord::new("pushrod.panel");

    (other.width, other.height) = (200, 100);

    let other = file.add_object(None, other);

    file.add_form("Other", other);
    save_project(&mut project, file, &app::registry()).unwrap();
    fs::write(root.join(FILE), SOURCE).unwrap();
    root
}

/// The window with the sample project open.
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
    /// Opens the sample project in the Designer.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = sample(dir.path());
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let project = open_project(&root).unwrap();

        app::set_project(&mut state, &mut engine, project);

        let mut fixture = Self {
            _dir: dir,
            root,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Opens the sample project in the Code tab.
    fn in_code() -> Self {
        let mut fixture = Self::new();

        fixture.press(Key::F(12), Modifiers::empty());
        assert_eq!(fixture.state.editor.active(), EditorTab::Code);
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

    /// Presses and releases a key.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.state,
        );
        self.engine
            .dispatch(InputEvent::KeyUp { key, modifiers }, &mut self.state);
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

    /// Puts the caret at the start of some text, or after it.
    fn caret_at(&mut self, text: &str, after: bool) {
        let at = self.code().find(text).unwrap() + if after { text.len() } else { 0 };

        self.editor().set_caret(at);
        self.settle();
    }

    /// The object selected in the designer.
    fn selected(&mut self) -> Option<u32> {
        let form = self.state.designer.form().unwrap();

        match self.engine.widgets().design_selection() {
            [] => None,
            [id] => (0..10).find(|&object| form.id(object) == Some(*id)),
            _ => panic!("several widgets are selected"),
        }
    }

    /// The text of a text widget.
    fn text(&mut self, id: u32) -> String {
        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// The text of every status bar field.
    fn status(&mut self) -> Vec<String> {
        let parts = self
            .engine
            .widgets()
            .get_as::<StatusBar>(self.state.ids.status_bar)
            .unwrap()
            .fields();

        parts.into_iter().map(|id| self.text(id)).collect()
    }

    /// The page the inspector shows.
    fn inspector_page(&mut self) -> Option<usize> {
        self.engine
            .widgets()
            .get_as::<TabView>(self.state.ids.inspector.tabs)
            .unwrap()
            .selected_page()
    }

    /// The first form's handler file on disk.
    fn on_disk(&self) -> String {
        fs::read_to_string(self.root.join(FILE)).unwrap()
    }

    /// Opens a form from the drawer.
    fn open(&mut self, form: &str) {
        assert!(app::open_resource(
            &mut self.state,
            &mut self.engine,
            ResourceKind::Forms,
            form
        ));
        self.settle();
    }
}

/// The text of each guarded range of a source.
fn guarded(source: &str) -> Vec<&str> {
    guarded_lines(source, |name| name.starts_with("on_"))
        .into_iter()
        .map(|range| &source[range])
        .collect()
}

#[test]
fn the_header_the_signatures_and_the_braces_are_guarded() {
    assert_eq!(
        guarded(SOURCE),
        [
            "//! The handlers of the form.\n//! Write code inside the function bodies.\n",
            "pub fn on_ok_button_clicked(state: &mut crate::AppState) {\n",
            "}\n",
            "pub fn on_cancel_button_clicked(state: &mut crate::AppState) {\n",
            "}\n",
        ]
    );
}

#[test]
fn guards_fit_unusual_functions() {
    // On one line, the body between the braces stays open.
    assert_eq!(guarded("pub fn on_a() {}\n"), ["pub fn on_a() {", "}\n"]);
    assert_eq!(guarded("pub fn on_a() { b(); }"), ["pub fn on_a() {", "}"]);
    // An empty body, a signature over several lines, and no newline at the end.
    assert_eq!(guarded("fn on_a() {\n}"), ["fn on_a() {\n", "}"]);
    assert_eq!(
        guarded("fn on_a(\n    x: u8,\n) {\n    y();\n}"),
        ["fn on_a(\n    x: u8,\n) {\n", "}"]
    );
    // Nothing generated.
    assert!(guarded("fn mine() {\n}\n").is_empty());
    assert!(guarded("").is_empty());
}

#[test]
fn the_code_tab_shows_the_handler_file() {
    let mut f = Fixture::in_code();

    assert_eq!(f.code(), SOURCE);
    assert_eq!(f.editor().guarded_ranges().len(), 5);
    assert_eq!(f.engine.widgets().focused(), Some(f.state.ids.code));
    assert!(!f.state.status.modified);

    // The editor fills the Code page.
    let page = f.state.ids.editor_tabs.code;
    let extent = f.engine.widgets().get(page).unwrap().get_size();

    assert_eq!(pushrod::widget::Widget::get_size(f.editor()), extent);
}

#[test]
fn guarded_lines_cannot_be_edited_but_bodies_can() {
    let mut f = Fixture::in_code();

    // In and at both edges of the header, a signature, and a closing brace.
    for (text, after) in [
        ("//! The", false),
        ("handlers", false),
        ("pub fn on_ok", false),
        ("on_ok", true),
        ("clicked(", true),
        ("AppState) {", true),
        ("}\n\nfn helper", false),
    ] {
        f.caret_at(text, after);
        f.type_text("x");
        assert_eq!(f.code(), SOURCE, "typed at {text:?}");
        assert!(!f.state.status.modified);
    }

    // Neither can a guarded line be deleted.
    f.caret_at("clicked(", true);
    f.press(Key::Backspace, Modifiers::empty());
    f.press(Key::Delete, Modifiers::empty());
    assert_eq!(f.code(), SOURCE);

    f.caret_at("state.save();", true);
    f.type_text(" x();");
    assert_eq!(f.code(), SOURCE.replace("save();", "save(); x();"));
    assert!(f.state.status.modified);

    // The developer's own function is not guarded at all.
    f.caret_at("fn helper", true);
    f.type_text("s");
    assert!(f.code().contains("fn helpers() {"));
}

#[test]
fn the_caret_in_a_handler_selects_its_widget() {
    let mut f = Fixture::in_code();

    assert_eq!(f.selected(), None);

    f.caret_at("state.save", false);
    assert_eq!(f.selected(), Some(OK));

    let ids = f.state.ids.inspector;

    assert_eq!(f.text(ids.name), "OkButton");
    assert_eq!(f.text(ids.details), "Button · ID 1 · pushrod.button");
    assert_eq!(f.text(ids.events), "Handler: on_ok_button_clicked");

    // On the signature too, with the keyboard.
    f.caret_at("pub fn on_cancel", false);
    assert_eq!(f.selected(), Some(OK + 1));
    f.press(Key::Up, Modifiers::empty());
    f.press(Key::Up, Modifiers::empty());

    // The developer's own function is no widget's: it is named, and the selection stays.
    assert_eq!(f.selected(), Some(OK + 1));
    assert_eq!(f.text(ids.name), "helper");
    assert_eq!(f.text(ids.events), "Handler: helper");

    // Back in the Designer, the widget is selected there.
    f.press(Key::F(12), Modifiers::empty());
    assert_eq!(f.selected(), Some(OK + 1));
    assert_eq!(f.text(ids.name), "CancelButton");
}

#[test]
fn a_click_in_a_handler_selects_its_widget() {
    let mut f = Fixture::in_code();
    let origin = {
        let id = f.state.ids.code;

        f.engine.widgets().absolute_origin(id)
    };
    let position = point(origin.x + 120, origin.y + 4 + 4 * 18 + 9);

    for event in [
        InputEvent::MouseMove { position },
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
        f.engine.dispatch(event, &mut f.state);
    }

    f.settle();
    assert_eq!(f.state.editor.views().unwrap().code.caret.line, 5);
    assert_eq!(f.selected(), Some(OK));
}

#[test]
fn the_inspector_shows_events_while_the_code_tab_is_active() {
    let mut f = Fixture::new();

    assert_eq!(f.inspector_page(), Some(InspectorTab::Properties.index()));
    f.press(Key::F(12), Modifiers::empty());
    assert_eq!(f.inspector_page(), Some(InspectorTab::Events.index()));
    f.press(Key::F(12), Modifiers::empty());
    assert_eq!(f.inspector_page(), Some(InspectorTab::Properties.index()));
    assert_ne!(f.engine.widgets().focused(), Some(f.state.ids.code));
}

#[test]
fn the_status_bar_shows_the_file_and_the_caret() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save", false);
    assert_eq!(
        f.status(),
        [
            "sample-app.prsc",
            "main_window.rs",
            "Ln 5, Col 5",
            "Rust",
            view::READ_ONLY_HINT
        ]
    );

    f.press(Key::F(12), Modifiers::empty());
    assert_eq!(f.status()[1], "MainWindow · 2 widgets");
    assert_eq!(f.status()[4], "");
}

#[test]
fn editing_keys_edit_the_code_and_not_the_form() {
    let mut f = Fixture::in_code();
    let objects = f.state.resources.as_ref().unwrap().objects.len();

    f.caret_at("state.save", false);
    assert_eq!(f.selected(), Some(OK));

    // Delete and Cut would remove the selected widget in the Designer.
    f.press(Key::Delete, Modifiers::empty());
    assert!(f.code().contains("    tate.save();"));

    for command in [
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::Delete,
        Command::Duplicate,
        Command::SelectAll,
    ] {
        assert!(!command.applies(&f.state.context()), "{command:?}");
    }

    assert_eq!(f.state.resources.as_ref().unwrap().objects.len(), objects);
    assert_eq!(f.selected(), Some(OK));

    // They are the form's again in the Designer.
    f.press(Key::F(12), Modifiers::empty());
    assert!(Command::Delete.applies(&f.state.context()));
}

#[test]
fn undo_and_redo_work_on_the_code_in_the_code_tab() {
    let mut f = Fixture::in_code();

    assert!(!Command::Undo.applies(&f.state.context()));
    f.caret_at("state.save();", true);
    f.type_text("z");
    assert!(Command::Undo.applies(&f.state.context()));

    f.run(Command::Undo);
    assert_eq!(f.code(), SOURCE);
    assert_eq!(f.state.code.buffer().unwrap().text, SOURCE);
    assert!(!Command::Undo.applies(&f.state.context()));

    f.run(Command::Redo);
    assert!(f.code().contains("save();z"));

    // The designer has its own history: nothing was changed on the form.
    f.press(Key::F(12), Modifiers::empty());
    assert!(!Command::Undo.applies(&f.state.context()));
}

#[test]
fn functions_are_followed_while_the_code_does_not_parse() {
    let mut f = Fixture::in_code();

    // An open bracket and a new line: the parser may lose what follows.
    f.caret_at("state.save();", true);
    f.type_text("\nfoo(((\n");

    if !f.code().contains("foo(((") {
        panic!("the body could not be edited");
    }

    let before = f.state.code.buffer().unwrap().functions.clone();
    let names: Vec<&str> = before.iter().map(|g| g.name.as_str()).collect();

    assert_eq!(
        names,
        ["on_ok_button_clicked", "helper", "on_cancel_button_clicked"]
    );

    let text = f.code();

    for function in &before {
        assert!(text[function.range.clone()].contains(&function.name));
        assert_eq!(
            function.line,
            text[..function.range.start].matches('\n').count() + 1
        );
    }

    f.caret_at("state.close", false);
    assert_eq!(f.selected(), Some(OK + 1));
    f.type_text("y");
    assert!(f.code().contains("ystate.close"));

    // Still guarded, also after opening another form and coming back.
    f.open("Other");
    f.open("MainWindow");
    f.caret_at("on_cancel", true);

    let text = f.code();

    f.type_text("x");
    assert_eq!(f.code(), text);
}

#[test]
fn functions_are_found_by_line() {
    let f = Fixture::in_code();
    let functions = &f.state.code.buffer().unwrap().functions;

    assert!(function_at(functions, 3).is_none());
    assert_eq!(function_at(functions, 4).unwrap().object, Some(OK));
    assert_eq!(function_at(functions, 6).unwrap().object, Some(OK));
    assert!(function_at(functions, 7).is_none());
    assert_eq!(function_at(functions, 9).unwrap().object, None);
    assert!(function_at(functions, 40).is_none());
}

#[test]
fn each_form_keeps_its_unsaved_code_and_its_place() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save();", true);
    f.type_text("z");

    let caret = f.state.editor.views().unwrap().code.caret;

    // A form with no handler file starts with the stub, and is not changed by being shown.
    f.open("Other");
    assert!(
        f.code()
            .starts_with("//! The handlers of the `Other` form.")
    );
    assert!(!f.state.code.buffer().unwrap().is_modified());

    f.open("MainWindow");
    assert!(f.code().contains("save();z"));
    assert_eq!(f.state.editor.views().unwrap().code.caret, caret);
    assert_eq!(f.on_disk(), SOURCE);
}

#[test]
fn save_writes_the_code_and_the_wiring() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save();", true);
    f.type_text("z();");

    let code = f.code();

    f.run(Command::Save);
    assert_eq!(f.on_disk(), code);
    assert!(!f.state.status.modified);
    assert!(view::edits(&f.state.code).is_empty());

    let wiring = fs::read_to_string(f.root.join("src/generated/main_window_wiring.rs")).unwrap();

    assert!(wiring.contains("on_ok_button_clicked"));

    // The history survives a save.
    f.run(Command::Undo);
    assert_eq!(f.code(), SOURCE);
    assert!(f.state.status.modified);
}

#[test]
fn a_handler_typed_by_hand_is_guarded_once_saved() {
    let mut f = Fixture::in_code();

    f.caret_at("fn helper() {", false);
    f.type_text("pub fn on_ok_button_focus_gained() {}\n\n");
    assert_eq!(f.editor().guarded_ranges().len(), 5);

    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);
    assert_eq!(f.editor().guarded_ranges().len(), 7);

    // Its body, on the same line, is still open.
    f.caret_at("gained() {", true);
    f.type_text("a();");
    assert!(f.code().contains("gained() {a();}"));
}

#[test]
fn save_refuses_code_with_syntax_errors() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save();", true);
    f.type_text("foo((");
    f.run(Command::Save);

    assert!(f.state.message.contains("syntax errors"));
    assert_eq!(f.on_disk(), SOURCE);
    assert!(f.state.status.modified);
    assert!(Project::load(&f.root).is_ok());
}

#[test]
fn save_never_overwrites_a_file_changed_elsewhere() {
    let mut f = Fixture::in_code();
    let theirs = format!("{SOURCE}\n// From another editor.\n");

    f.caret_at("state.save();", true);
    f.type_text("z();");
    fs::write(f.root.join(FILE), &theirs).unwrap();
    f.run(Command::Save);

    assert!(f.state.message.contains("changed outside Chassis"));
    assert_eq!(f.on_disk(), theirs);
    assert!(f.state.status.modified);
}

#[test]
fn code_without_edits_is_read_again_from_disk() {
    let mut f = Fixture::in_code();
    let theirs = format!("{SOURCE}\n// From another editor.\n");

    fs::write(f.root.join(FILE), &theirs).unwrap();
    f.press(Key::F(12), Modifiers::empty());
    f.press(Key::F(12), Modifiers::empty());
    assert_eq!(f.code(), theirs);
}

#[test]
fn the_first_code_of_a_form_adds_its_file_and_module() {
    let mut f = Fixture::in_code();

    f.open("Other");

    let end = f.code().len();

    f.editor().set_caret(end);
    f.settle();
    f.type_text("\nfn mine() {}\n");
    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);

    let written = fs::read_to_string(f.root.join("src/forms/other.rs")).unwrap();
    let modules = fs::read_to_string(f.root.join("src/forms/mod.rs")).unwrap();

    assert_eq!(written, f.code());
    assert_eq!(modules.matches("pub mod other;").count(), 1);
    assert_eq!(modules.matches("pub mod main_window;").count(), 1);
}

/// Renames a form in the resource file, as the drawer's Rename does.
fn rename(f: &mut Fixture, name: &str) {
    let mut file: FormFile = f.state.resources.clone().unwrap();

    file.forms[0].name = name.to_string();
    chassis::resource_commands::install(&mut f.state, &mut f.engine, file, None);
    f.settle();
}

#[test]
fn unsaved_code_follows_a_renamed_form() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save();", true);
    f.type_text("z();");
    rename(&mut f, "ContactList");
    assert!(f.code().contains("save();z();"));

    let code = f.code();

    f.run(Command::Save);
    assert!(!f.state.status.modified, "{}", f.state.message);
    assert!(!f.root.join(FILE).exists());
    assert_eq!(
        fs::read_to_string(f.root.join("src/forms/contact_list.rs")).unwrap(),
        code
    );
}

#[test]
fn another_project_starts_with_its_own_code() {
    let mut f = Fixture::in_code();

    f.caret_at("state.save();", true);
    f.type_text("z();");

    let dir = TempDir::new().unwrap();
    let project = new_project(dir.path().join("second-app"), &app::registry()).unwrap();

    app::set_project(&mut f.state, &mut f.engine, project);
    f.settle();
    assert!(
        f.code()
            .starts_with("//! The handlers of the `MainWindow` form.")
    );
    assert!(view::edits(&f.state.code).is_empty());
    assert!(!f.state.status.modified);
}
