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

//! Tests for the assistant's write tools, driven headless on a new project: recorded tool-call
//! transcripts (`tests/transcripts/*.json`) are replayed through the same entry point the MCP
//! server uses, with no model.  Each write tool validates, applies through undo, and reports
//! what changed; `apply_form` builds a whole form or changes nothing; and each call is one undo
//! step of its own, named for its request.
//!
//! A transcript is a JSON object with a `description` and `calls`.  Each call has a `tool` and
//! its `arguments`, and says what to expect: `expect`, a part of the result it must hold
//! (objects by key, arrays element by element), or `error`, a part of the error's message; and
//! `absent`, texts the result must not hold.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::assistant::{self, tools_write};
use chassis::project::{new_project, open_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, SymbolKind};
use pushrod::geometry::size;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A tool call the window is asked to run.
struct Call(String, Value);

/// What the last call returned.
type Answer = Rc<RefCell<Option<Result<Value, String>>>>;

/// The window with a new project open on its form `MainWindow`.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
    /// The last call's answer.
    answer: Answer,
}

impl Fixture {
    /// Creates a project, opens it, and has the window run [`Call`]s as the server does.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");

        new_project(&root, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let answer: Answer = Rc::new(RefCell::new(None));
        let written = answer.clone();

        engine.on_custom::<Call, _>(move |state: &mut ChassisState, ui, _, Call(name, args)| {
            *written.borrow_mut() = Some(assistant::run_tool(state, ui, name, args));
        });
        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            engine,
            state,
            answer,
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

    /// Runs a tool call in the window.
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        self.engine.sender().post(
            EventTarget::ApplicationOnly,
            Call(name.to_string(), arguments),
        );
        self.settle();
        self.answer
            .borrow_mut()
            .take()
            .expect("the window ran the call")
    }

    /// Runs a tool call that must succeed.
    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        self.call(name, arguments)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    /// Runs a tool call that must fail, and returns its message.
    fn error(&mut self, name: &str, arguments: Value) -> String {
        match self.call(name, arguments) {
            Ok(result) => panic!("{name} succeeded: {result}"),
            Err(message) => message,
        }
    }

    /// Returns the resource file.
    fn file(&self) -> FormFile {
        self.state.resources.clone().unwrap()
    }

    /// Returns how many steps the undo history holds.
    fn undo_len(&self) -> usize {
        self.engine.undo_stack().undo_len()
    }

    /// Returns the name of the step Undo takes back.
    fn undo_name(&self) -> Option<String> {
        self.engine.undo_stack().undo_description()
    }

    /// Returns whether a widget of a name is in the resource file.
    fn has_widget(&self, name: &str) -> bool {
        self.file()
            .symbols
            .iter()
            .any(|s| s.kind == SymbolKind::Id && s.name == name)
    }
}

/// Checks that a value holds what is expected: every key of an expected object, with a value
/// that matches, and arrays of the same length, element by element.
fn matches(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|a| matches(a, value))),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len()
                && actual.iter().zip(expected).all(|(a, e)| matches(a, e))
        }
        _ => actual == expected,
    }
}

/// Replays one transcript, call by call, checking each against what it expects.
fn replay(path: &Path) {
    let transcript: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let mut f = Fixture::new();

    for (index, call) in transcript["calls"].as_array().unwrap().iter().enumerate() {
        let tool = call["tool"].as_str().unwrap();
        let at = format!("{name}, call {} ({tool})", index + 1);
        let reply = f.call(tool, call["arguments"].clone());
        let text = match (&reply, call.get("error")) {
            (Ok(result), None) => {
                if let Some(expected) = call.get("expect") {
                    assert!(matches(result, expected), "{at}: got {result}");
                }

                result.to_string()
            }
            (Err(message), Some(expected)) => {
                let expected = expected.as_str().unwrap();

                assert!(message.contains(expected), "{at}: got {message}");
                message.clone()
            }
            (Ok(result), Some(_)) => panic!("{at}: succeeded with {result}"),
            (Err(message), None) => panic!("{at}: {message}"),
        };

        for absent in call["absent"].as_array().into_iter().flatten() {
            let absent = absent.as_str().unwrap();

            assert!(!text.contains(absent), "{at}: holds {absent}: {text}");
        }
    }
}

#[test]
fn recorded_transcripts_replay_without_a_model() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/transcripts");
    let mut paths: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();

    paths.sort();
    assert!(paths.len() >= 4, "transcripts in {}", folder.display());

    for path in paths {
        replay(&path);
    }
}

#[test]
fn every_write_tool_validates_applies_through_undo_and_reports() {
    let mut f = Fixture::new();

    f.ok(
        "apply_form",
        json!({
            "request": "set up",
            "form": "MainWindow",
            "widgets": [
                { "type": "Group Box", "name": "DetailsBox", "x": 10, "y": 10,
                  "width": 200, "height": 120 },
                { "type": "Button", "name": "OkButton", "x": 10, "y": 150 },
            ],
        }),
    );

    let calls = [
        ("create_form", json!({ "name": "AboutDialog" })),
        (
            "add_widget",
            json!({ "type": "Button", "name": "HelpButton", "x": 8, "y": 8,
                               "properties": { "text": "Help" } }),
        ),
        (
            "set_properties",
            json!({ "widget": "OkButton",
                                   "properties": { "text": "Save", "enabled": false } }),
        ),
        (
            "move_widget",
            json!({ "widget": "OkButton", "x": 40, "parent": "DetailsBox" }),
        ),
        ("delete_widget", json!({ "widget": "DetailsBox" })),
        (
            "set_layout",
            json!({ "widget": "DetailsBox", "layout": "column" }),
        ),
        (
            "rename",
            json!({ "widget": "OkButton", "name": "SaveButton" }),
        ),
        (
            "add_resource",
            json!({ "kind": "strings", "name": "GREETING", "text": "Hi" }),
        ),
        ("set_string", json!({ "name": "FAREWELL", "text": "Bye" })),
        (
            "apply_form",
            json!({ "form": "MainWindow", "layout": "row",
                               "widgets": [{ "type": "Label", "name": "Title" }] }),
        ),
    ];

    assert_eq!(calls.len(), tools_write::tools().len());

    for (number, (tool, mut arguments)) in calls.into_iter().enumerate() {
        let request = format!("request {number}");
        let before = f.file();
        let steps = f.undo_len();

        arguments["request"] = json!(request);

        let result = f.ok(tool, arguments);

        assert_eq!(f.undo_len(), steps + 1, "{tool} is one undo step");
        assert_eq!(
            f.undo_name(),
            Some(format!("Assistant: {request}")),
            "{tool}"
        );
        assert_eq!(result["undo_step"], json!(format!("Assistant: {request}")));
        assert!(
            !result["changes"].as_array().unwrap().is_empty(),
            "{tool} reports what changed: {result}"
        );
        assert_ne!(f.file(), before, "{tool} changed the project");

        f.ok("edit.undo", Value::Null);
        assert_eq!(f.file(), before, "{tool} is undone");
        assert_eq!(f.undo_len(), steps, "{tool}");

        f.ok("edit.redo", Value::Null);
        assert_ne!(f.file(), before, "{tool} is redone");
        f.ok("edit.undo", Value::Null);
        assert_eq!(f.file(), before, "{tool} is undone after a redo");
    }
}

#[test]
fn a_refused_call_changes_nothing_and_says_why() {
    let mut f = Fixture::new();

    f.ok(
        "add_widget",
        json!({ "request": "add OK", "type": "Button", "name": "OkButton" }),
    );

    let before = f.file();
    let steps = f.undo_len();
    let refused = [
        (
            "create_form",
            json!({ "request": "r", "name": "lower case" }),
        ),
        ("add_widget", json!({ "request": "r", "type": "Buton" })),
        (
            "add_widget",
            json!({ "request": "r", "type": "Button", "name": "OkButton" }),
        ),
        (
            "add_widget",
            json!({ "request": "r", "type": "Button", "name": "NewButton",
                               "properties": { "text": "New", "txet": "x" } }),
        ),
        (
            "set_properties",
            json!({ "request": "r", "widget": "OkButton",
                                   "properties": { "enabled": "yes" } }),
        ),
        (
            "move_widget",
            json!({ "request": "r", "widget": "OkButton" }),
        ),
        (
            "move_widget",
            json!({ "request": "r", "widget": "OkButton", "parent": "OkButton" }),
        ),
        (
            "delete_widget",
            json!({ "request": "r", "widget": "MainWindow" }),
        ),
        (
            "set_layout",
            json!({ "request": "r", "widget": "OkButton", "layout": "row" }),
        ),
        (
            "rename",
            json!({ "request": "r", "widget": "OkButton", "name": "bad name" }),
        ),
        (
            "add_resource",
            json!({ "request": "r", "kind": "strings", "name": "two words" }),
        ),
        (
            "set_string",
            json!({ "request": "r", "name": "bad name", "text": "x" }),
        ),
        ("add_widget", json!({ "type": "Button" })),
    ];

    for (tool, arguments) in refused {
        let message = f.error(tool, arguments.clone());

        assert!(!message.is_empty(), "{tool} {arguments}");
        assert_eq!(f.file(), before, "{tool} {arguments}: {message}");
        assert_eq!(f.undo_len(), steps, "{tool} {arguments}: {message}");
    }

    assert_eq!(
        f.error("add_widget", json!({ "request": "r", "type": "Buton" })),
        "`Buton` is not a widget type; did you mean `Button`?"
    );
    assert!(
        f.error(
            "set_properties",
            json!({ "request": "r", "widget": "OkButton",
                    "properties": { "text": "Fine", "txet": "x" } })
        )
        .contains("step 2 (widget.set_property): `txet` is not a property of `OkButton`; did you mean `text`?")
    );
}

#[test]
fn each_call_is_one_undo_step() {
    let mut f = Fixture::new();
    let before = f.file();
    let steps = f.undo_len();
    let turn = "add a Cancel button";

    f.ok(
        "add_widget",
        json!({ "request": turn, "type": "Button", "name": "CancelButton", "x": 10, "y": 10 }),
    );

    let added = f.file();

    f.ok(
        "set_properties",
        json!({ "request": turn, "widget": "CancelButton", "properties": { "text": "Cancel" } }),
    );
    // Reading in between records nothing.
    f.ok("get_form", json!({}));
    f.ok(
        "move_widget",
        json!({ "request": turn, "widget": "CancelButton", "x": 100 }),
    );
    f.ok(
        "add_resource",
        json!({ "request": turn, "kind": "strings", "name": "CANCEL", "text": "Cancel" }),
    );

    // Each change is a step of its own, named for the request.
    assert_eq!(f.undo_len(), steps + 4);
    assert_eq!(
        f.undo_name().as_deref(),
        Some("Assistant: add a Cancel button")
    );

    let turn_done = f.file();

    f.ok(
        "add_widget",
        json!({ "request": "add a Help button", "type": "Button", "name": "HelpButton" }),
    );
    assert_eq!(f.undo_len(), steps + 5);

    f.ok("edit.undo", Value::Null);
    assert_eq!(f.file(), turn_done);

    // One undo takes back one change; the first call's change is still there.
    for _ in 0..3 {
        f.ok("edit.undo", Value::Null);
    }

    assert_eq!(f.file(), added);
    f.ok("edit.undo", Value::Null);
    assert_eq!(f.file(), before);
    assert!(!f.has_widget("CancelButton"));

    // Redo brings it all back, and the canvas shows the file.
    for _ in 0..4 {
        f.ok("edit.redo", Value::Null);
    }

    assert_eq!(f.file(), turn_done);

    let form = f.ok("get_form", json!({}));

    assert!(form.to_string().contains("CancelButton"), "{form}");
}

#[test]
fn a_turn_ends_when_the_person_changes_something() {
    let mut f = Fixture::new();
    let steps = f.undo_len();
    let turn = "add buttons";

    f.ok(
        "add_widget",
        json!({ "request": turn, "type": "Button", "name": "FirstButton" }),
    );
    // The person sets a property in between: the next call starts a new step.
    f.ok(
        "widget.set_property",
        json!({ "widget": "FirstButton", "property": "text", "value": "One" }),
    );
    f.ok(
        "add_widget",
        json!({ "request": turn, "type": "Button", "name": "SecondButton" }),
    );

    assert_eq!(f.undo_len(), steps + 3);
}

#[test]
fn apply_form_builds_a_whole_form_in_one_call() {
    let mut f = Fixture::new();
    let steps = f.undo_len();
    let result = f.ok(
        "apply_form",
        json!({
            "request": "build a login dialog",
            "form": "LoginDialog",
            "layout": "column",
            "widgets": [
                { "type": "Label", "name": "Title", "properties": { "text": "Sign in" } },
                { "type": "Group Box", "name": "Fields", "layout": "form", "children": [
                    { "type": "Text Field", "name": "UserField" },
                    { "type": "Text Field", "name": "PasswordField" },
                ] },
                { "type": "Row", "name": "Buttons", "children": [
                    { "type": "Button", "name": "CancelButton", "properties": { "text": "Cancel" } },
                    { "type": "Button", "properties": { "text": "Sign In" } },
                ] },
            ],
        }),
    );

    assert_eq!(f.undo_len(), steps + 1);
    assert_eq!(
        f.undo_name().as_deref(),
        Some("Assistant: build a login dialog")
    );
    assert_eq!(result["changes"][0]["kind"], "form_created");

    let file = f.file();
    let form = file.form("LoginDialog").expect("the form was created");
    let names: Vec<String> = file
        .children(form.root)
        .into_iter()
        .map(|object| chassis::editors::references::widget_name(&file, object))
        .collect();

    assert_eq!(names, ["Title", "Fields", "Buttons"]);
    assert!(f.has_widget("Button1"), "an unnamed widget is numbered");
    assert_eq!(f.state.status.form.as_ref().unwrap().name, "LoginDialog");

    // Applied again, the form's widgets are replaced, not added to.
    f.ok(
        "apply_form",
        json!({
            "request": "simplify the login dialog",
            "form": "LoginDialog",
            "widgets": [{ "type": "Label", "name": "Title", "properties": { "text": "Hello" } }],
        }),
    );

    let file = f.file();
    let form = file.form("LoginDialog").unwrap();

    assert_eq!(file.children(form.root).len(), 1);
    assert!(!f.has_widget("UserField"));
}

#[test]
fn apply_form_changes_nothing_when_the_description_is_wrong() {
    let mut f = Fixture::new();
    let before = f.file();
    let steps = f.undo_len();
    let cases = [
        (
            json!([{ "type": "Group Box", "children": [{ "type": "Buton" }] }]),
            "`Buton` is not a widget type; did you mean `Button`?",
        ),
        (
            json!([{ "type": "Button", "name": "Same" }, { "type": "Label", "name": "Same" }]),
            "`Same`",
        ),
        (
            json!([{ "type": "Button", "children": [{ "type": "Label" }] }]),
            "holds no widgets",
        ),
        (
            json!([{ "type": "Button", "properties": { "enabled": "yes" } }]),
            "`enabled` takes true or false",
        ),
        (json!([{ "type": "Button", "name": "lower" }]), "`lower`"),
    ];

    for (widgets, expected) in cases {
        let message = f.error(
            "apply_form",
            json!({ "request": "r", "form": "BrokenDialog", "widgets": widgets }),
        );

        assert!(message.contains(expected), "{message}");
        assert_eq!(f.file(), before, "{message}");
        assert_eq!(f.undo_len(), steps, "{message}");
        assert_eq!(f.state.status.form.as_ref().unwrap().name, "MainWindow");
    }
}

#[test]
fn what_changed_is_selected_on_the_canvas() {
    let mut f = Fixture::new();

    f.ok(
        "add_widget",
        json!({ "request": "add OK", "type": "Button", "name": "OkButton" }),
    );

    let form = f.state.designer.form().unwrap();
    let file = f.file();
    let object = file
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == "OkButton")
        .unwrap()
        .id;
    let id = form.id(object).unwrap();

    assert_eq!(f.engine.widgets().design_selection(), [id]);
}

#[test]
fn add_widget_takes_a_place_in_the_layout() {
    let mut f = Fixture::new();

    f.ok(
        "apply_form",
        json!({
            "request": "stack",
            "form": "MainWindow",
            "layout": "column",
            "widgets": [{ "type": "Button", "name": "A" }, { "type": "Button", "name": "C" }],
        }),
    );
    f.ok(
        "add_widget",
        json!({ "request": "insert", "type": "Button", "name": "B", "index": 1 }),
    );

    let file = f.file();
    let root = file.form("MainWindow").unwrap().root;
    let names: Vec<String> = file
        .children(root)
        .into_iter()
        .map(|object| chassis::editors::references::widget_name(&file, object))
        .collect();

    assert_eq!(names, ["A", "B", "C"]);
}

#[test]
fn the_write_tools_are_offered_next_to_the_read_tools() {
    let names: Vec<&str> = tools_write::tools().iter().map(|tool| tool.name).collect();

    assert_eq!(
        names,
        [
            "create_form",
            "add_widget",
            "set_properties",
            "move_widget",
            "delete_widget",
            "set_layout",
            "rename",
            "add_resource",
            "set_string",
            "apply_form",
        ]
    );
}
