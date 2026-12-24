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

//! Tests for the assistant's code tools, driven headless on a sample project: a widget's events
//! are listed with their handlers, a handler is created, read, and replaced, a body that would
//! break the code is refused, the application state is found, the API summary is offered as a
//! resource, and a handler file changed on disk is reloaded in the Code tab.

use std::fs;
use std::time::Instant;

use chassis::app::{self, ChassisState, Command, WINDOW_H, WINDOW_W};
use chassis::assistant::tools_code::{self, API_SUMMARY, API_URI};
use chassis::assistant::tools_read;
use chassis::code::view;
use chassis::editor_tabs::EditorTab;
use chassis::project::{new_project, open_project, save_project};
use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The window with a project whose form `MainWindow` holds an `OkButton` and an `AgreeBox`.
struct Fixture {
    /// Keeps the project's folder.
    dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens the project, with the form open in the designer.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let widgets = [
            ("pushrod.button", "OkButton", "OK"),
            ("pushrod.check_box", "AgreeBox", "I agree"),
        ];

        for (number, (type_name, name, text)) in (1u32..).zip(widgets) {
            let mut widget = ObjectRecord::new(type_name);

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);
            widget
                .properties
                .push(Property::named("text", FormValue::Text(text.into())));
            assert_eq!(file.add_object(Some(0), widget), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        save_project(&mut project, file, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self { dir, engine, state };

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

    /// Runs a code tool.
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let reply = tools_code::run(&mut self.state, &mut self.engine, name, &arguments)
            .unwrap_or_else(|| panic!("`{name}` is not a code tool"));

        self.settle();
        reply
    }

    /// Runs a code tool that must succeed.
    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        self.call(name, arguments)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// Returns the path of a file of the project.
    fn path(&self, rel: &str) -> std::path::PathBuf {
        self.dir.path().join("sample-app").join(rel)
    }

    /// Returns the text of the Code tab's editor.
    fn editor_text(&mut self) -> String {
        let id = self.state.ids.code;

        self.engine
            .widgets()
            .get_as::<CodeEditor>(id)
            .map(CodeEditor::text)
            .unwrap_or_default()
    }
}

/// Finds one event in `list_events`'s answer.
fn event<'a>(list: &'a Value, name: &str) -> &'a Value {
    list["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event"] == name)
        .unwrap_or_else(|| panic!("no event {name} in {list}"))
}

#[test]
fn a_widgets_events_are_listed_with_their_handlers() {
    let mut f = Fixture::new();
    let list = f.ok("list_events", json!({ "widget": "OkButton" }));

    assert_eq!(list["form"], "MainWindow");
    assert_eq!(list["type"], "pushrod.button");

    let clicked = event(&list, "Clicked");

    assert_eq!(clicked["handler"], "on_ok_button_clicked");
    assert_eq!(clicked["default"], true);
    assert_eq!(clicked["has_handler"], false);
    assert_eq!(clicked["can_have_handler"], true);
    assert_eq!(clicked["params"], json!([]));

    let toggled = f.ok("list_events", json!({ "widget": "AgreeBox" }));

    assert_eq!(
        event(&toggled, "Toggled")["params"],
        json!([{ "name": "checked", "type": "bool" }])
    );
    assert!(
        f.call("list_events", json!({ "widget": "Nobody" }))
            .unwrap_err()
            .contains("no widget named `Nobody`")
    );
}

#[test]
fn a_handler_is_created_read_and_replaced() {
    let mut f = Fixture::new();
    let missing = f.ok(
        "get_handler",
        json!({ "widget": "OkButton", "event": "clicked" }),
    );

    assert_eq!(missing["exists"], false);
    assert_eq!(missing["handler"], "on_ok_button_clicked");
    assert_eq!(missing["file"], FILE);

    let created = f.ok(
        "set_handler",
        json!({ "widget": "OkButton", "event": "Clicked", "body": "state.count += 1;" }),
    );

    assert_eq!(created["created"], true);
    assert_eq!(created["handler"], "on_ok_button_clicked");
    assert_eq!(created["body"], "state.count += 1;");
    assert_eq!(f.state.editor.active(), EditorTab::Code);
    assert!(f.state.status.modified, "the handler is an unsaved change");
    assert!(
        f.editor_text()
            .contains("Ui<'_, AppState>) {\n    state.count += 1;\n}")
    );

    let read = f.ok(
        "get_handler",
        json!({ "widget": "OkButton", "event": "Clicked" }),
    );

    assert_eq!(read["exists"], true);
    assert_eq!(read["body"], "state.count += 1;");
    assert!(
        read["signature"]
            .as_str()
            .unwrap()
            .starts_with("pub fn on_ok_button_clicked(state: &mut AppState")
    );

    let replaced = f.ok(
        "set_handler",
        json!({
            "widget": "OkButton",
            "event": "Clicked",
            "body": "if state.count > 3 {\n    state.count = 0;\n}",
        }),
    );

    assert_eq!(replaced["created"], false);
    assert!(
        f.editor_text()
            .contains("{\n    if state.count > 3 {\n        state.count = 0;\n    }\n}")
    );
    assert_eq!(
        f.ok(
            "get_handler",
            json!({ "widget": "OkButton", "event": "Clicked" })
        )["body"],
        "if state.count > 3 {\n    state.count = 0;\n}"
    );

    let listed = f.ok("list_events", json!({ "widget": "OkButton" }));

    assert_eq!(event(&listed, "Clicked")["has_handler"], true);
}

#[test]
fn a_handler_gets_its_events_parameters() {
    let mut f = Fixture::new();

    f.ok(
        "set_handler",
        json!({ "widget": "AgreeBox", "event": "Toggled", "body": "state.agreed = checked;" }),
    );

    let read = f.ok(
        "get_handler",
        json!({ "widget": "AgreeBox", "event": "Toggled" }),
    );

    assert!(
        read["signature"]
            .as_str()
            .unwrap()
            .ends_with("checked: bool)")
    );
    assert_eq!(read["body"], "state.agreed = checked;");
}

#[test]
fn a_body_that_would_break_the_code_changes_nothing() {
    let mut f = Fixture::new();

    f.ok(
        "set_handler",
        json!({ "widget": "OkButton", "event": "Clicked", "body": "go();" }),
    );

    let before = f.editor_text();

    for body in ["go(", "}\n\npub fn sneaky() {", "let = ;"] {
        let error = f
            .call(
                "set_handler",
                json!({ "widget": "OkButton", "event": "Clicked", "body": body }),
            )
            .unwrap_err();

        assert!(error.contains("does not fit"), "{body}: {error}");
        assert_eq!(f.editor_text(), before, "{body}");
    }

    let error = f
        .call(
            "set_handler",
            json!({ "widget": "OkButton", "event": "Pressed!", "body": "" }),
        )
        .unwrap_err();

    assert!(error.contains("its events are"), "{error}");
}

#[test]
fn a_refused_body_adds_no_handler() {
    let mut f = Fixture::new();

    // Open the form's code with another handler, so there is text to compare.
    f.ok(
        "set_handler",
        json!({ "widget": "AgreeBox", "event": "Toggled", "body": "state.agreed = checked;" }),
    );

    let before = f.editor_text();

    for body in ["go(", "}\n\npub fn sneaky() {", "let = ;"] {
        let error = f
            .call(
                "set_handler",
                json!({ "widget": "OkButton", "event": "Clicked", "body": body }),
            )
            .unwrap_err();

        assert!(error.contains("does not fit"), "{body}: {error}");
        assert!(error.contains("on_ok_button_clicked"), "{body}: {error}");
        assert_eq!(f.editor_text(), before, "{body}");
    }

    let read = f.ok(
        "get_handler",
        json!({ "widget": "OkButton", "event": "Clicked" }),
    );

    assert_eq!(read["exists"], false);
}

#[test]
fn the_application_state_is_found_in_the_projects_sources() {
    let mut f = Fixture::new();
    let found = f.ok("get_state_type", Value::Null);

    assert_eq!(found["name"], "AppState");
    assert_eq!(found["path"], "crate::AppState");
    assert_eq!(found["file"], "src/main.rs");
    assert!(
        found["definition"]
            .as_str()
            .unwrap()
            .contains("pub struct AppState")
    );
    assert!(
        found["handler_signature"]
            .as_str()
            .unwrap()
            .contains("state: &mut AppState")
    );

    // A project that keeps it in a module of its own.
    fs::write(
        f.path("src/main.rs"),
        "mod app;\nuse app::AppState;\nfn main() {}\n",
    )
    .unwrap();
    fs::write(
        f.path("src/app.rs"),
        "/// Everything the window shows.\npub struct AppState {\n    pub count: u32,\n}\n\nimpl AppState {\n    pub fn reset(&mut self) {}\n}\n",
    )
    .unwrap();

    let moved = f.ok("get_state_type", Value::Null);

    assert_eq!(moved["file"], "src/app.rs");
    assert_eq!(moved["line"], 1);
    assert_eq!(moved["methods"], json!(["pub fn reset(&mut self)"]));
}

#[test]
fn the_api_summary_is_a_resource() {
    let mut f = Fixture::new();
    let list = tools_read::run(&f.state, f.engine.widgets(), "resources/list", &Value::Null)
        .unwrap()
        .unwrap();
    let api = list
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["uri"] == API_URI)
        .expect("the API summary is listed");

    assert_eq!(api["mimeType"], "text/markdown");

    let read = tools_read::run(
        &f.state,
        f.engine.widgets(),
        "resources/read",
        &json!({ "uri": API_URI }),
    )
    .unwrap()
    .unwrap();

    assert_eq!(read, json!(API_SUMMARY));
    assert!(API_SUMMARY.contains("## `pushrod::engine::Ui`"));
}

#[test]
fn a_handler_file_changed_on_disk_is_reloaded() {
    let mut f = Fixture::new();

    f.ok(
        "set_handler",
        json!({ "widget": "OkButton", "event": "Clicked", "body": "go();" }),
    );
    // Saved, so the Code tab holds what is on disk.
    let save = f.state.action(Command::Save).unwrap();

    assert!(f.engine.trigger_action(save));
    f.settle();
    assert!(!view::reload_changed(&mut f.state, &mut f.engine));

    // Another editor, such as Claude Code, writes the file.
    let on_disk = fs::read_to_string(f.path(FILE)).unwrap();
    let edited = on_disk.replace("go();", "stop();");

    fs::write(f.path(FILE), &edited).unwrap();

    // The file watcher's timer notices it.
    let later = Instant::now() + view::DISK_CHECK * 2;

    f.engine.advance(later, &mut f.state);
    f.settle();

    assert_eq!(f.editor_text(), edited);
    assert!(
        f.state.message.contains("changed on disk"),
        "{}",
        f.state.message
    );
    assert_eq!(
        f.ok(
            "get_handler",
            json!({ "widget": "OkButton", "event": "Clicked" })
        )["body"],
        "stop();"
    );

    // Unsaved edits are never replaced.
    f.ok(
        "set_handler",
        json!({ "widget": "OkButton", "event": "Clicked", "body": "mine();" }),
    );
    fs::write(f.path(FILE), on_disk).unwrap();
    assert!(!view::reload_changed(&mut f.state, &mut f.engine));
    assert!(f.editor_text().contains("mine();"));
}
