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

//! Tests for opening the project in the developer's IDE, driven headless with a launcher that
//! records what it would have started.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::build::errors::{self, CompileError};
use chassis::commands::{Command, CommandContext};
use chassis::debug::Ide;
use chassis::debug::ide_config::LAUNCH_JSON;
use chassis::debug::open_in_ide::{self, Launcher, Place, Request};
use chassis::editor_tabs::EditorTab;
use chassis::project::{Project, new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::Widget;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::toolbar::Toolbar;
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The handler file: the OK button's handler.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    let total = 3;
}
";

/// The OK button's object.
const OK: u32 = 1;

/// A project whose main window has an OK button with a handler.
fn project() -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("demo");
    let mut project = new_project(&root, &app::registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let mut widget = ObjectRecord::new("pushrod.button");

    (widget.x, widget.y, widget.width, widget.height) = (20, 44, 120, 36);
    widget
        .properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));
    assert_eq!(file.add_object(Some(0), widget), OK);
    file.add_symbol(SymbolKind::Id, OK, "OkButton");
    save_project(&mut project, file, &app::registry()).unwrap();
    fs::write(root.join(FILE), SOURCE).unwrap();

    (dir, open_project(&root).unwrap())
}

/// A Chassis window with the project and its form open.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    root: PathBuf,
    requests: Arc<Mutex<Vec<Request>>>,
    _dir: TempDir,
}

impl Window {
    /// Opens the window with a preferred IDE.
    fn open(ide: Ide) -> Self {
        let (dir, project) = project();
        let root = project.root().to_path_buf();
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let record = requests.clone();

        state.settings.debugging.preferred = ide;
        state.launcher = Launcher::new(move |request| {
            record.lock().unwrap().push(request.clone());
            Ok(())
        });
        app::set_project(&mut state, &mut engine, project);

        let mut window = Self {
            engine,
            state,
            root,
            requests,
            _dir: dir,
        };

        window.settle();
        window
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Shows the Code tab and types into the handler's body, without saving.
    fn edit_code(&mut self) {
        self.show_code();
        assert!(chassis::code::view::go_to(
            &mut self.state,
            &mut self.engine,
            5,
            5
        ));
        self.settle();
        self.engine.dispatch(
            InputEvent::Text("let more = 4; ".to_string()),
            &mut self.state,
        );
        self.settle();
        assert!(!self.saved().contains("let more = 4;"));
    }

    /// The handler file as it is on disk.
    fn saved(&self) -> String {
        fs::read_to_string(self.root.join(FILE)).unwrap()
    }

    /// Lists a build error in a file, then opens it in the IDE from the list's menu.
    fn open_listed_error(&mut self, file: &str) {
        let error = CompileError {
            file: PathBuf::from(file),
            line: 2,
            column: 7,
            code: None,
            message: "broken".to_string(),
        };

        errors::receive(&mut self.state, &mut self.engine, &[error]);
        chassis::output_panel::show(self.engine.widgets(), &self.state.ids.workspace, true);
        self.settle();

        let at = self.inside(self.state.ids.output.errors);

        self.click_at(at, MouseButton::Right);

        let (item, label) = self.menu().remove(0);

        assert_eq!(label, "Open in VS Code");

        let at = self.inside(item);

        self.click_at(at, MouseButton::Left);
    }

    /// Clicks a point.
    fn click_at(&mut self, position: Point, button: MouseButton) {
        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Returns a point just inside a widget's upper left-hand corner.
    fn inside(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);

        point(origin.x + 10, origin.y + 5)
    }

    /// Clicks a widget.
    fn click(&mut self, id: WidgetId) {
        let at = self.inside(id);

        self.click_at(at, MouseButton::Left);
    }

    /// Runs a command, if it is enabled.
    fn run(&mut self, command: Command) -> bool {
        let action = self.state.action(command).unwrap();
        let ran = self.engine.trigger_action(action);

        self.settle();
        ran
    }

    /// The toolbar's button texts.
    fn tools(&mut self) -> Vec<(WidgetId, String)> {
        let items = self
            .engine
            .widgets()
            .get_as::<Toolbar>(self.state.ids.toolbar)
            .unwrap()
            .items();

        items
            .into_iter()
            .map(|id| {
                let button = self.engine.widgets().get_as::<ImageButton>(id).unwrap();

                (id, button.get_text())
            })
            .collect()
    }

    /// The button above the code: whether it is hidden, and its text.
    fn code_button(&mut self) -> (bool, String) {
        let id = self.state.ids.editor_tabs.open_in_ide;
        let button = self.engine.widgets().get_as::<Button>(id).unwrap();

        (button.is_hidden(), button.get_text())
    }

    /// Shows the Code tab.
    fn show_code(&mut self) {
        assert!(self.run(Command::SwitchTab));
        assert_eq!(self.state.editor.active(), EditorTab::Code);
    }

    /// The labels of the open menu's items, with their IDs.
    fn menu(&mut self) -> Vec<(WidgetId, String)> {
        let popup = self.engine.widgets().open_popups()[0];
        let items = self.engine.widgets().get_as::<Menu>(popup).unwrap().items();

        items
            .into_iter()
            .filter_map(|id| {
                let item = self.engine.widgets().get_as::<MenuItem>(id)?;

                Some((id, item.get_text()))
            })
            .collect()
    }

    /// Right-clicks the OK button on the design surface.
    fn right_click_ok(&mut self) {
        let id = self.state.designer.form().unwrap().id(OK).unwrap();
        let at = self.inside(id);

        self.click_at(at, MouseButton::Right);
    }

    /// The requests made so far.
    fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}

/// The arguments of a request as text.
fn arguments(request: &Request) -> Vec<String> {
    request
        .arguments()
        .into_iter()
        .map(|a: OsString| a.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn both_ides_are_given_the_same_file_line_and_column() {
    let place = Place {
        file: PathBuf::from("/p/src/main.rs"),
        line: 12,
        column: 5,
    };
    let request = |ide| Request {
        ide,
        project: PathBuf::from("/p"),
        place: Some(place.clone()),
    };

    assert_eq!(
        arguments(&request(Ide::VsCode)),
        ["/p", "--goto", "/p/src/main.rs:12:5"]
    );

    // JetBrains counts columns from 0.
    for ide in [Ide::RustRover, Ide::IntelliJ] {
        assert_eq!(
            arguments(&request(ide)),
            ["/p", "--line", "12", "--column", "4", "/p/src/main.rs"]
        );
    }

    let project = Request {
        ide: Ide::VsCode,
        project: PathBuf::from("/p"),
        place: None,
    };

    assert_eq!(arguments(&project), ["/p"]);
}

#[test]
fn the_programs_are_found_on_path_and_in_applications() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let applications = dir.path().join("Applications");
    let bundled = applications.join("RustRover 2026.3.app/Contents/MacOS");

    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&bundled).unwrap();
    fs::write(bin.join("code.cmd"), "").unwrap();
    fs::write(bundled.join("rustrover"), "").unwrap();

    let path = std::env::join_paths([&bin]).unwrap();
    let find =
        |ide| open_in_ide::find_program(ide, Some(&path), std::slice::from_ref(&applications));

    assert_eq!(find(Ide::VsCode), Some(bin.join("code.cmd")));
    assert_eq!(find(Ide::RustRover), Some(bundled.join("rustrover")));
    assert_eq!(find(Ide::IntelliJ), None);
    assert_eq!(find(Ide::None), None);
}

#[test]
fn the_commands_need_a_preferred_ide_and_the_code_tab() {
    let context = CommandContext {
        project_open: true,
        code: true,
        ide: true,
        ..CommandContext::default()
    };

    assert!(Command::OpenInIde.applies(&context));
    assert!(Command::DebugInIde.applies(&context));
    assert!(!Command::OpenInIde.applies(&CommandContext {
        code: false,
        ..context
    }));

    for command in [Command::OpenInIde, Command::DebugInIde] {
        assert!(!command.applies(&CommandContext {
            ide: false,
            ..context
        }));
    }

    let shortcut = Command::OpenInIde.shortcut().unwrap();

    assert_eq!(shortcut.key, chassis::commands::OPEN_IN_IDE_KEY);
}

#[test]
fn without_a_preferred_ide_the_buttons_are_hidden() {
    let mut window = Window::open(Ide::None);

    assert!(window.tools().iter().all(|(_, t)| !t.starts_with("Debug")));
    window.show_code();
    assert!(window.code_button().0);
    assert!(!window.run(Command::OpenInIde));
    assert!(!window.run(Command::DebugInIde));

    assert!(window.run(Command::SwitchTab));
    window.right_click_ok();
    assert!(window.menu().iter().all(|(_, t)| !t.starts_with("Go to")));
    assert!(window.requests().is_empty());
}

#[test]
fn the_buttons_name_the_preferred_ide_and_follow_it() {
    let mut window = Window::open(Ide::VsCode);
    let texts: Vec<String> = window.tools().into_iter().map(|(_, t)| t).collect();
    let run = texts.iter().position(|t| t == "Run").unwrap();

    assert_eq!(texts[run + 1], "Debug in VS Code");
    assert!(window.code_button().0, "only with the Code tab");
    window.show_code();
    assert_eq!(window.code_button(), (false, "Open in VS Code".to_string()));

    window.state.settings.debugging.preferred = Ide::RustRover;
    app::refresh(&mut window.engine, &window.state);
    window.settle();

    let texts: Vec<String> = window.tools().into_iter().map(|(_, t)| t).collect();

    assert_eq!(texts[run + 1], "Debug in RustRover");
    assert_eq!(texts.iter().filter(|t| t.starts_with("Debug")).count(), 1);
    assert_eq!(window.code_button().1, "Open in RustRover");

    window.state.settings.debugging.preferred = Ide::None;
    app::refresh(&mut window.engine, &window.state);
    window.settle();

    assert!(window.tools().iter().all(|(_, t)| !t.starts_with("Debug")));
    assert!(window.code_button().0);
}

#[test]
fn the_button_above_the_code_opens_the_caret_in_the_ide() {
    let mut window = Window::open(Ide::VsCode);

    window.show_code();
    assert!(chassis::code::view::go_to(
        &mut window.state,
        &mut window.engine,
        5,
        9
    ));
    window.settle();
    window.click(window.state.ids.editor_tabs.open_in_ide);

    assert_eq!(
        window.requests(),
        [Request {
            ide: Ide::VsCode,
            project: window.root.clone(),
            place: Some(Place {
                file: window.root.join(FILE),
                line: 5,
                column: 9,
            }),
        }]
    );
    assert_eq!(
        window.state.message,
        format!("Opening {FILE}:5:9 in VS Code")
    );
}

#[test]
fn a_launcher_that_fails_says_why_in_the_status_bar() {
    let mut window = Window::open(Ide::RustRover);

    window.state.launcher = Launcher::new(|_| Err("RustRover could not be started".into()));
    window.show_code();
    assert!(window.run(Command::OpenInIde));

    assert_eq!(window.state.message, "RustRover could not be started");
}

#[test]
fn the_debug_button_opens_the_project_with_chassis_configuration_first() {
    let mut window = Window::open(Ide::VsCode);
    let launch = window.root.join(LAUNCH_JSON);
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&launch).unwrap()).unwrap();

    json["configurations"]
        .as_array_mut()
        .unwrap()
        .insert(0, serde_json::json!({ "name": "Mine", "type": "lldb" }));
    fs::write(&launch, json.to_string()).unwrap();

    let button = window
        .tools()
        .into_iter()
        .find(|(_, t)| t == "Debug in VS Code")
        .unwrap()
        .0;

    window.click(button);

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&launch).unwrap()).unwrap();

    assert_eq!(json["configurations"][0]["name"], "Chassis: demo");
    assert_eq!(json["configurations"][1]["name"], "Mine");
    assert_eq!(
        window.requests(),
        [Request {
            ide: Ide::VsCode,
            project: window.root.clone(),
            place: None,
        }]
    );
    assert!(
        window.state.message.contains("Chassis: demo"),
        "{}",
        window.state.message
    );
}

#[test]
fn go_to_handler_on_the_design_surface_opens_the_handler() {
    let mut window = Window::open(Ide::RustRover);

    window.right_click_ok();

    let item = window
        .menu()
        .into_iter()
        .find(|(_, t)| t == "Go to Handler in RustRover")
        .unwrap()
        .0;
    let at = window.inside(item);

    window.click_at(at, MouseButton::Left);

    let requests = window.requests();
    let place = requests[0].place.as_ref().unwrap();

    assert_eq!(requests.len(), 1);
    assert_eq!(place.file, window.root.join(FILE));
    assert_eq!(place.line, 5, "in the body of the handler");
    assert_eq!(window.state.editor.active(), EditorTab::Code);
}

#[test]
fn a_right_click_on_an_error_opens_it_in_the_ide() {
    let mut window = Window::open(Ide::VsCode);

    window.open_listed_error("src/main.rs");

    assert_eq!(
        window.requests()[0].place,
        Some(Place {
            file: window.root.join("src/main.rs"),
            line: 2,
            column: 7,
        })
    );
}

#[test]
fn an_error_in_a_workspace_member_opens_from_the_workspace_folder() {
    let mut window = Window::open(Ide::VsCode);
    let workspace = window.root.parent().unwrap().to_path_buf();

    fs::write(
        workspace.join("Cargo.toml"),
        "[workspace]\nmembers = [\"demo\"]\n",
    )
    .unwrap();
    // A member has no workspace table of its own.
    let manifest = window.root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();

    assert!(!text.contains("[workspace]"), "{text}");
    window.open_listed_error("demo/src/main.rs");

    assert_eq!(
        window.requests()[0].place.as_ref().unwrap().file,
        workspace.canonicalize().unwrap().join("demo/src/main.rs")
    );
}

#[test]
fn unsaved_code_is_saved_before_the_ide_opens() {
    let mut window = Window::open(Ide::VsCode);

    window.edit_code();
    assert!(window.run(Command::OpenInIde));

    assert!(window.saved().contains("let more = 4;"));
    assert_eq!(window.requests().len(), 1);
}

#[test]
fn unsaved_code_is_saved_before_debugging_in_the_ide() {
    let mut window = Window::open(Ide::VsCode);

    window.edit_code();
    assert!(window.run(Command::DebugInIde));

    assert!(window.saved().contains("let more = 4;"));
    assert_eq!(window.requests().len(), 1);
}

#[test]
fn unsaved_code_is_saved_before_an_error_opens_in_the_ide() {
    let mut window = Window::open(Ide::VsCode);

    window.edit_code();
    window.open_listed_error("src/main.rs");

    assert!(window.saved().contains("let more = 4;"));
    assert_eq!(window.requests().len(), 1);
}
